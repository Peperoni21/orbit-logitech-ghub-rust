use super::*;
use crate::{
    lighting,
    profiles::{self, Library, Model, Setting, Slot},
};

pub(super) struct Editor {
    owner: Model,
    i: usize,
    name: String,
    confirm: bool,
    problem: Option<String>,
}
pub(super) struct Quick {
    pub slots: Library,
    pub legacy: Vec<Profile>,
    pub editor: Option<Editor>,
    pub requested: Option<(Model, usize)>,
    last: Vec<(Model, usize)>,
    undo: Vec<(Model, Setting)>,
}
impl Quick {
    pub fn new(slots: Library, legacy: Vec<Profile>) -> Self {
        Self {
            slots,
            legacy,
            editor: None,
            requested: None,
            last: vec![],
            undo: vec![],
        }
    }
    fn select(&mut self, model: Model, i: usize) {
        self.last.retain(|(m, _)| *m != model);
        self.last.push((model, i));
    }
    pub fn manage(&mut self, owner: Model, i: usize) {
        let name = self
            .slots
            .slot(owner, i)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        self.editor = Some(Editor {
            owner,
            i,
            name,
            confirm: false,
            problem: None,
        });
    }
}
fn summary(value: Setting) -> String {
    match value {
        Setting::Mouse(m) => {
            let dpi = if m.x == m.y {
                m.x.to_string()
            } else {
                format!("{} × {}", m.x, m.y)
            };
            tr_format!(
                "{dpi} DPI   ·   {} Гц   ·   Отрыв {}",
                "{dpi} DPI   ·   {} Hz   ·   Lift-off {}",
                m.hz,
                m.lift
            )
        }
        Setting::Hero(m) => format!(
            "{} DPI{}",
            m.dpi,
            m.hz.map(|hz| tr_format!("   ·   {hz} Гц", "   ·   {hz} Hz"))
                .unwrap_or_default()
        ),
        Setting::Sound(s) => {
            s.eq.map(|[a, b, c, d, e]| format!("EQ    {a:+}    {b:+}    {c:+}    {d:+}    {e:+}"))
                .unwrap_or_else(|| tr("Параметры гарнитуры", "Headset settings").into())
        }
        Setting::Lighting(s) => {
            let [r, g, b] = s.rgb;
            format!("#{r:02X}{g:02X}{b:02X}    ·    {}%", s.brightness)
        }
    }
}
impl Hub {
    pub(super) fn model(&self) -> Option<Model> {
        let live = self.live.as_ref()?;
        match self.page {
            Page::Mouse if live.mouse.is_ok() => Some(Model::Superlight),
            Page::Hero if live.hero().is_some() => Some(Model::G403),
            Page::Headset if live.has_headset() => Some(Model::ProX2),
            Page::Extra(k) => live
                .extra(k)?
                .lighting
                .map(|status| Model::keyboard(status.target)),
            _ => None,
        }
    }
    fn keyboard_status(&self) -> Option<lighting::Status> {
        let Page::Extra(k) = self.page else {
            return None;
        };
        self.live.as_ref()?.extra(k)?.lighting
    }
    fn setting(&self, model: Model, draft: bool) -> Option<Setting> {
        let live = self.live.as_ref()?;
        match model {
            Model::Keyboard(..) => {
                let status = self.keyboard_status()?;
                if draft {
                    Some(Setting::Lighting(self.lights.value(status)))
                } else {
                    status.last.map(Setting::Lighting)
                }
            }
            Model::G403 => if draft {
                self.hero_draft
            } else {
                live.hero().map(|d| d.current)
            }
            .map(Setting::Hero),
            other => other.extract(if draft { self.draft } else { live.values() }),
        }
    }
    fn stage(&mut self, value: Setting) {
        match value {
            Setting::Mouse(s) => {
                self.draft.mouse = Some(s);
                self.split = s.x != s.y;
                self.disconnected.mouse = None;
            }
            Setting::Hero(s) => self.hero_draft = Some(s),
            Setting::Sound(settings) => {
                self.draft.overlay(Draft {
                    hardware: settings,
                    ..Default::default()
                });
                self.eq = settings.eq.is_some()
            }
            Setting::Lighting(s) => {
                if let Some(status) = self.keyboard_status() {
                    self.lights.edit(status, s)
                }
            }
        }
        self.message.clear();
        self.warning = false;
    }
    fn active(&self, model: Model) -> Option<usize> {
        let current = self.setting(model, false)?;
        if Some(current) != self.setting(model, true) {
            return None;
        }
        let same = |i: usize| {
            self.quick
                .slots
                .slot(model, i)
                .is_some_and(|p| p.setting == current)
        };
        self.quick
            .last
            .iter()
            .find(|(m, i)| *m == model && same(*i))
            .map(|(_, i)| *i)
            .or_else(|| (0..profiles::COUNT).find(|i| same(*i)))
    }
    pub(super) fn press_slot(&mut self, i: usize) {
        let Some(model) = self.model() else { return };
        if self.pending.is_some() || i >= profiles::COUNT {
            return;
        }
        let Some(value) = self.setting(model, true) else {
            return;
        };
        let Some(requested) = self.quick.slots.slot(model, i).map(|s| s.setting) else {
            let result = self.quick.slots.set(
                model,
                i,
                Some(Slot {
                    name: String::new(),
                    setting: value,
                }),
            );
            if result.is_ok() {
                self.quick.select(model, i)
            }
            let n = i + 1;
            self.feedback(
                result,
                &tr_format!(
                    "Профиль {n} сохранён. Нажмите для применения",
                    "Profile {n} saved. Click to apply"
                ),
            );
            return;
        };
        let Some(live) = self.live.as_ref() else {
            return;
        };
        match model.command(requested, live, self.keyboard_status()) {
            Ok(task) => {
                self.run(task);
                if self.pending.is_some() {
                    self.quick.requested = Some((model, i));
                    if value != requested {
                        self.quick.undo.retain(|(m, _)| *m != model);
                        self.quick.undo.push((model, value));
                    }
                    self.stage(requested)
                }
            }
            Err(e) => self.feedback(Err(e), ""),
        }
    }
    pub(super) fn finish_slot(&mut self, ok: bool) {
        if let Some((model, i)) = self.quick.requested.take() {
            if ok {
                self.quick.select(model, i);
                let n = i + 1;
                self.message = if matches!(model, Model::Keyboard(..)) {
                    tr_format!(
                        "Профиль {n} отправлен на клавиатуру",
                        "Profile {n} sent to keyboard"
                    )
                } else {
                    tr_format!("Профиль {n} применён", "Profile {n} applied")
                };
            }
        }
    }
    pub(super) fn quick_row(&mut self, ui: &mut Ui, o: Pos2) {
        let Some(model) = self.model() else { return };
        let chosen = self.active(model);
        let y = 145.;
        let can_edit = self.pending.is_none();
        let ready = can_edit && self.setting(model, true).is_some();
        let p = ui.painter().clone();
        label(
            &p,
            o + vec2(0., y),
            tr("Профили", "Profiles"),
            14.,
            SOFT,
            true,
        );
        for i in 0..profiles::COUNT {
            let r = box_at(o, 79. + 41. * i as f32, y - 16., 35., 32.);
            let slot = self.quick.slots.slot(model, i);
            let n = i + 1;
            let response = ui.interact(
                r,
                ui.id().with(("slot", i)),
                if ready {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let hovered = ready && (response.hovered() || response.has_focus());
            let active = chosen == Some(i);
            let bg = if active {
                ACCENT
            } else if hovered {
                RAIL
            } else if slot.is_some() {
                FILL
            } else {
                CARD
            };
            p.rect_filled(r, 6., bg);
            if slot.is_none() || response.has_focus() {
                p.rect_stroke(
                    r,
                    6.,
                    Stroke::new(1_f32, if response.has_focus() { TEXT } else { BORDER }),
                    StrokeKind::Inside,
                );
            }
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                n.to_string(),
                font(14., true),
                if active {
                    SIDE
                } else if slot.is_some() || hovered {
                    TEXT
                } else {
                    MUTED
                },
            );
            if let Some(Slot {
                setting: Setting::Lighting(paint),
                ..
            }) = slot
            {
                let [r0, g, b] = paint.rgb;
                p.circle_filled(
                    r.right_top() + vec2(-5., 5.),
                    3.,
                    Color32::from_rgb(r0, g, b),
                );
            }
            let hint = if let Some(slot) = slot {
                let title = if slot.name.is_empty() {
                    tr_format!("Профиль {n}", "Profile {n}")
                } else {
                    slot.name.clone()
                };
                format!(
                    "{}\n{}\n{}",
                    title,
                    summary(slot.setting),
                    tr(
                        "Клик — применить, ПКМ — изменить",
                        "Click to apply, right-click to edit"
                    )
                )
            } else {
                tr_format!(
                    "Сохранить текущие настройки в профиль {n}",
                    "Save current settings to profile {n}"
                )
            };
            let response = response.on_hover_text(if !ready && self.pending.is_none() {
                tr(
                    "Включите устройство для работы с профилями",
                    "Turn the device on to use profiles",
                )
                .into()
            } else {
                hint
            });
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
            }
            if ready && response.clicked() {
                self.press_slot(i)
            }
            if ready && response.secondary_clicked() {
                self.quick.manage(model, i)
            }
        }
        let r = box_at(o, 288., y - 16., 38., 32.);
        let menu = ui
            .interact(r, ui.id().with("profiles-menu"), Sense::click())
            .on_hover_text(tr("Настроить профили", "Manage profiles"));
        let hovered = can_edit && (menu.hovered() || menu.has_focus());
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
        }
        p.rect_filled(r, 6., if hovered { RAIL } else { FILL });
        for dx in [-6., 0., 6.] {
            p.circle_filled(r.center() + vec2(dx, 0.), 1.6, SOFT);
        }
        if can_edit && menu.clicked() {
            self.quick.manage(model, chosen.unwrap_or(0))
        }
    }

    pub(super) fn profile_editor(&mut self, ctx: &Context) {
        let Some(mut edit) = self.quick.editor.take() else {
            return;
        };
        let model = edit.owner;
        if self.model() != Some(model) {
            return;
        }
        let mut close = false;
        let mut select = None;
        let frame = Frame::NONE
            .corner_radius(13)
            .inner_margin(24)
            .fill(BG)
            .stroke(Stroke::new(1_f32, BORDER));
        let modal = Modal::new(Id::new("profile-manager"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(502.);
                ui.spacing_mut().item_spacing = vec2(8., 10.);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Профили", "Profiles"))
                            .font(font(23., true))
                            .color(TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui
                            .add_sized([34., 30.], Button::new(RichText::new("×").size(21.)))
                            .clicked()
                    });
                });
                let intro = tr(
                    "Свободный номер сохраняет настройки. Занятый сразу применяет их.",
                    "An empty slot saves your edits. A filled slot applies them immediately.",
                );
                ui.label(RichText::new(intro).color(SOFT));
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
                select = group(ui, r, &["1", "2", "3", "4", "5"], Some(edit.i), ACCENT);
                let available = (ctx.content_rect().height() - 215.).max(156.);
                ScrollArea::vertical()
                    .id_salt("slots-scroll")
                    .min_scrolled_height(available)
                    .max_height(available)
                    .show(ui, |ui| close |= self.edit_slot(ui, &mut edit));
            });
        if !close && !modal.should_close() {
            if let Some(i) = select {
                self.quick.manage(model, i)
            } else {
                self.quick.editor = Some(edit)
            }
        }
    }

    fn edit_slot(&mut self, ui: &mut Ui, edit: &mut Editor) -> bool {
        ui.set_width(ui.available_width());
        let model = edit.owner;
        let existing = self.quick.slots.slot(model, edit.i).cloned();
        let details = existing
            .as_ref()
            .map(|s| summary(s.setting))
            .unwrap_or_else(|| tr("Свободный профиль", "Empty profile").to_owned());
        ui.label(RichText::new(details).color(SOFT));
        if ui
            .add(
                TextEdit::singleline(&mut edit.name)
                    .desired_width(f32::INFINITY)
                    .margin(vec2(10., 8.))
                    .char_limit(26)
                    .hint_text(tr("Название профиля", "Profile name")),
            )
            .changed()
        {
            edit.confirm = false;
        }
        let current = self.setting(model, true);
        let change = ui
            .horizontal(|ui| {
                let caption = if existing.is_some() {
                    tr("Заменить текущими", "Replace with current")
                } else {
                    tr("Сохранить текущие", "Save current")
                };
                let btn = Button::new(RichText::new(caption).color(SIDE).font(font(14., true)))
                    .fill(ACCENT)
                    .min_size(vec2(184., 36.));
                if ui.add_enabled(current.is_some(), btn).clicked() {
                    return current.map(|setting| {
                        Some(Slot {
                            name: edit.name.trim().into(),
                            setting,
                        })
                    });
                }
                let existing = existing?;
                let rename = Button::new(tr("Переименовать", "Rename")).min_size(vec2(128., 36.));
                if ui
                    .add_enabled(existing.name != edit.name.trim(), rename)
                    .clicked()
                {
                    return Some(Some(Slot {
                        name: edit.name.trim().into(),
                        ..existing
                    }));
                }
                let clear = if edit.confirm {
                    tr("Точно очистить?", "Confirm clear?")
                } else {
                    tr("Очистить", "Clear")
                };
                if ui.add_sized([137., 36.], Button::new(clear)).clicked() {
                    if edit.confirm {
                        return Some(None);
                    }
                    edit.confirm = true;
                }
                None
            })
            .inner;
        if let Some(slot) = change {
            let clear = slot.is_none();
            match self.quick.slots.set(model, edit.i, slot) {
                Ok(()) => {
                    let message = if clear {
                        tr("Профиль очищен", "Profile cleared")
                    } else {
                        tr("Профиль сохранён", "Profile saved")
                    };
                    self.feedback(Ok(()), message);
                    return true;
                }
                Err(e) => edit.problem = Some(e),
            }
        }
        if let Some(e) = edit.problem.as_ref().or(self.quick.slots.error.as_ref()) {
            ui.colored_label(AMBER, e);
        }
        if model == Model::ProX2 {
            let note=tr(
                "Профили меняют настройки гарнитуры. Громкость и микрофон Windows остаются без изменений.",
                "Quick profiles store headset settings. Windows volume and microphone levels stay unchanged."
            );
            ui.label(RichText::new(note).color(MUTED));
        }
        if let Some((_, prior)) = self.quick.undo.iter().find(|(m, _)| *m == model).copied() {
            if ui
                .button(tr(
                    "Вернуть правки до переключения",
                    "Restore edits from before switching",
                ))
                .clicked()
            {
                self.stage(prior);
                return true;
            }
        }
        if matches!(model, Model::Superlight | Model::ProX2) {
            ui.separator();
            return self.profile_tools(ui, model);
        }
        false
    }

    fn profile_tools(&mut self, ui: &mut Ui, model: Model) -> bool {
        let live = self.live.as_ref().unwrap();
        let radio = live.mouse.as_ref().ok().filter(|m| !m.usb);
        let current = live.values();
        let mut prefs = self.prefs;
        let mut remember = if model == Model::Superlight {
            prefs.radio_hz.is_some()
        } else {
            prefs.eq.is_some()
        };
        if remember
            || if model == Model::Superlight {
                radio.is_some()
            } else {
                current.hardware.eq.is_some()
            }
        {
            let caption = if model == Model::Superlight {
                tr(
                    "Восстанавливать частоту LIGHTSPEED при подключении",
                    "Restore LIGHTSPEED polling rate on reconnect",
                )
            } else {
                tr(
                    "Восстанавливать EQ при подключении",
                    "Restore EQ on reconnect",
                )
            };
            if ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Checkbox::new(&mut remember, caption),
                )
                .changed()
            {
                if model == Model::Superlight {
                    prefs.radio_hz = radio.filter(|_| remember).map(|m| m.settings.hz)
                } else {
                    prefs.eq = current.hardware.eq.filter(|_| remember)
                }
                self.run(Task::Remember(prefs));
                return true;
            }
        }
        let mut chosen = None;
        ui.label(
            RichText::new(tr("Загрузить для просмотра", "Load for review"))
                .font(font(15., true))
                .color(TEXT),
        );
        ui.horizontal(|ui| {
            for (s, d) in [
                (tr("До изменений", "Before changes"), self.recovery.before),
                (
                    tr("Последняя отправка", "Last sent"),
                    self.recovery.requested,
                ),
            ] {
                let available = if model == Model::Superlight {
                    d.mouse.is_some()
                } else {
                    d.hardware != Default::default() || d.audio != Default::default()
                };
                if ui
                    .add_enabled(available, Button::new(s).min_size(vec2(160., 32.)))
                    .clicked()
                {
                    chosen = Some(d)
                }
            }
            let mut matching = self
                .quick
                .legacy
                .iter()
                .filter(|p| {
                    model.extract(p.settings).is_some()
                        || model == Model::ProX2 && p.settings.audio != Default::default()
                })
                .peekable();
            if matching.peek().is_some() {
                ui.spacing_mut().interact_size.y = 32.;
                ComboBox::from_id_salt("legacy-presets")
                    .selected_text(tr("Старые профили", "Legacy profiles"))
                    .width(158.)
                    .show_ui(ui, |ui| {
                        for p in matching {
                            if ui.selectable_label(false, &p.name).clicked() {
                                chosen = Some(p.settings)
                            }
                        }
                    });
            }
        });
        if let Some(e) = self.recovery_error.as_ref().or(self.legacy_error.as_ref()) {
            ui.colored_label(AMBER, e);
        }
        if let Some(mut from) = chosen {
            if model == Model::Superlight {
                from = Draft {
                    mouse: from.mouse,
                    ..Default::default()
                };
                if let Some(s) = from.mouse {
                    if let Ok(mouse) = &live.mouse {
                        if let Err(e) = mouse.validate(s) {
                            self.feedback(Err(e), "");
                            return true;
                        }
                    }
                }
            } else {
                from.mouse = None;
                self.eq = from.hardware.eq.is_some()
            }
            self.draft.overlay(from);
            self.split = self.draft.mouse.is_some_and(|s| s.x != s.y);
            self.feedback(
                Ok(()),
                tr(
                    "Проверьте значения перед применением",
                    "Review the values before applying",
                ),
            );
            return true;
        }
        false
    }
}
