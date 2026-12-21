use crate::lang::tr;
use crate::{
    control::*,
    tray::{self, Tray},
    Battery,
};
use egui::*;
mod art;
mod devices;
mod panels;
mod widgets;
pub use art::icon;
use widgets::*;
const BG: Color32 = Color32::from_rgb(15, 17, 21);
const CARD: Color32 = Color32::from_rgb(25, 28, 34);
const FILL: Color32 = Color32::from_rgb(38, 42, 50);
const RAIL: Color32 = Color32::from_rgb(61, 67, 79);
const BORDER: Color32 = Color32::from_rgb(46, 51, 60);
const TEXT: Color32 = Color32::from_rgb(240, 242, 245);
const SOFT: Color32 = Color32::from_rgb(177, 185, 201);
const MUTED: Color32 = Color32::from_rgb(141, 150, 166);
const LIME: Color32 = Color32::from_rgb(190, 241, 129);
const BLUE: Color32 = Color32::from_rgb(168, 185, 255);
const AMBER: Color32 = Color32::from_rgb(255, 182, 117);
fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");
    for (name, file) in [("body", "segoeui.ttf"), ("title", "seguisb.ttf")] {
        if let Ok(data) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
        }
    }
    if fonts.font_data.contains_key("body") {
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "body".into())
    }
    if fonts.families[&FontFamily::Proportional].is_empty() {
        if let Ok(bytes) = std::fs::read(dir.join("arial.ttf")) {
            fonts
                .font_data
                .insert("arial".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .insert(FontFamily::Proportional, vec!["arial".into()]);
        }
    }
    fonts.families.insert(
        FontFamily::Monospace,
        fonts.families[&FontFamily::Proportional].clone(),
    );
    let mut strong = fonts.families[&FontFamily::Proportional].clone();
    if fonts.font_data.contains_key("title") {
        strong.insert(0, "title".into())
    }
    fonts
        .families
        .insert(FontFamily::Name("strong".into()), strong);
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.visuals = Visuals::dark();
        s.visuals.window_fill = CARD;
        s.visuals.panel_fill = BG;
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.widgets.inactive.weak_bg_fill = FILL;
        s.visuals.widgets.hovered.weak_bg_fill = RAIL;
        s.visuals.widgets.active.weak_bg_fill = RAIL;
        s.visuals.selection.bg_fill = Color32::from_rgb(64, 78, 109);
        s.visuals.widgets.inactive.corner_radius = 8.into();
        s.text_styles.insert(TextStyle::Button, font(14., true));
        s.text_styles.insert(TextStyle::Body, font(14., false));
        s.text_styles.insert(TextStyle::Monospace, font(14., true));
    });
}
pub struct Orbit {
    worker: Worker,
    tray: Option<Tray>,
    live: Option<Live>,
    draft: Draft,
    prefs: Preferences,
    recovery: Recovery,
    disconnected: Draft,
    recovery_error: Option<String>,
    pending: Option<Task>,
    split: bool,
    eq: bool,
    modal: bool,
    inventory: bool,
    copied: bool,
    profiles: Vec<Profile>,
    name: String,
    save_error: Option<String>,
    message: String,
    warning: bool,
    confirm: Option<usize>,
}
impl Orbit {
    pub fn start(ctx: &Context, win: std::sync::Arc<winit::window::Window>) -> Self {
        style(ctx);
        let tray = Tray::create(&win);
        let worker = Worker::start(win, tray);
        let recovery = Recovery::load();
        let recovery_error = recovery.as_ref().err().cloned();
        let data = load();
        let save_error = data.as_ref().err().cloned();
        Self {
            worker,
            tray,
            live: None,
            draft: Draft::default(),
            prefs: Preferences::default(),
            recovery: recovery.unwrap_or_default(),
            disconnected: Draft::default(),
            recovery_error,
            pending: Some(Task::Scan),
            split: false,
            eq: false,
            modal: false,
            inventory: false,
            copied: false,
            profiles: data.unwrap_or_default(),
            name: String::new(),
            save_error,
            message: String::new(),
            warning: false,
            confirm: None,
        }
    }
    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }
    fn run(&mut self, task: Task) {
        if self.pending.is_some() {
            return;
        }
        if !matches!(
            task,
            Task::Scan | Task::Read | Task::Exit | Task::Remember(_)
        ) {
            let live = self.live.as_ref().map(Live::values).unwrap_or_default();
            self.recovery.record(live, task);
            if self.recovery_error.is_none() {
                self.recovery_error = self.recovery.save().err();
            }
        }
        if self.worker.tx.send(task).is_ok() {
            self.pending = Some(task);
        } else {
            self.warning = true;
            self.message = tr("Ошибка фоновой задачи", "Background task failed").into()
        }
    }
    fn accept(&mut self, update: Update) {
        self.copied = false;
        self.prefs = update.prefs;
        let old = self.live.as_ref().map(Live::values).unwrap_or_default();
        let original = update.live.values();
        self.draft = refresh_draft(
            self.draft,
            old,
            original,
            update.task,
            update.result.is_ok(),
            &mut self.disconnected,
        );
        if let Some(s) = self.draft.mouse {
            if s.x != s.y {
                self.split = true
            }
            if let Ok(m) = &update.live.mouse {
                if !m.steps.contains(&s.x) || !m.steps.contains(&s.y) {
                    self.draft.mouse = original.mouse
                }
            }
        }
        // Show the inventory on first launch even with neither PRO X model.
        // A subsequent background scan must never open a popup.
        if self.live.is_none()
            && original == Draft::default()
            && update
                .live
                .devices
                .as_ref()
                .is_ok_and(|list| list.iter().any(|d| !d.is_virtual()))
        {
            self.inventory = true;
        }
        self.live = Some(update.live);
        if self.pending.is_some_and(|t| !matches!(t, Task::Scan))
            && matches!(update.task, Task::Scan)
        {
            return;
        }
        if self.pending.is_some() || update.result.is_err() || !matches!(update.task, Task::Scan) {
            self.warning = update.result.is_err();
            self.message = match update.result {
                Ok(()) => match update.task {
                    Task::Scan | Task::Read => tr("Данные обновлены", "Devices refreshed").into(),
                    Task::Remember(_) => tr(
                        "Параметры восстановления сохранены",
                        "Restore options saved",
                    )
                    .into(),
                    Task::Mouse(_) => {
                        tr("Параметры мыши подтверждены", "Mouse settings confirmed").into()
                    }
                    Task::Onboard => tr(
                        "Встроенный профиль восстановлен",
                        "Onboard profile restored",
                    )
                    .into(),
                    _ => tr("Изменения звука подтверждены", "Audio changes confirmed").into(),
                },
                Err(e) => tr_format!("{e} · проверьте значения", "{e} · check settings"),
            };
        }
        self.pending = None;
    }
    fn profiles(&mut self, ctx: &Context) {
        let mut close = false;
        let frame = Frame::window(&ctx.style())
            .inner_margin(24)
            .corner_radius(16);
        let modal = Modal::new(Id::new("profiles")).frame(frame);
        let result = modal.show(ctx, |ui| {
            ui.set_width(410.);
            ui.spacing_mut().item_spacing = vec2(9., 10.);
            ui.heading(tr("Профили", "Profiles"));
            let live = self.live.as_ref().map(Live::values).unwrap_or_default();
            let radio = live.mouse.filter(|_| {
                self.live
                    .as_ref()
                    .is_some_and(|l| l.mouse.as_ref().is_ok_and(|m| !m.usb))
            });
            let mut next = self.prefs;
            let mut hz = next.radio_hz.is_some();
            let mut eq = next.eq.is_some();
            ui.label(
                RichText::new(tr(
                    "Восстановление при запуске и подключении",
                    "Restore on startup and reconnect",
                ))
                .strong(),
            );
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                let caption = next
                    .radio_hz
                    .map(|v| {
                        tr_format!(
                            "Частота LIGHTSPEED  ·  {v} Гц",
                            "LIGHTSPEED rate  ·  {v} Hz"
                        )
                    })
                    .unwrap_or(tr("Частота LIGHTSPEED", "LIGHTSPEED rate").into());
                if ui
                    .add_enabled(hz || radio.is_some(), Checkbox::new(&mut hz, caption))
                    .changed()
                {
                    next.radio_hz = radio.filter(|_| hz).map(|s| s.hz);
                }
                if ui
                    .add_enabled(
                        eq || live.hardware.eq.is_some(),
                        Checkbox::new(&mut eq, tr("Эквалайзер PRO X 2", "PRO X 2 equalizer")),
                    )
                    .changed()
                {
                    next.eq = live.hardware.eq.filter(|_| eq);
                }
            });
            if next != self.prefs {
                self.run(Task::Remember(next))
            }
            ui.label(
                RichText::new(tr(
                    "Запоминаются только подтверждённые значения.",
                    "Only confirmed values are saved.",
                ))
                .color(SOFT),
            );
            ui.separator();
            let note = tr(
                "После загрузки примените параметры для каждого устройства.",
                "Review the loaded settings and apply them to each device.",
            );
            ui.label(RichText::new(note).color(SOFT));
            ui.add_space(4.);
            let mut selected = None;
            if self.recovery.before != Draft::default()
                || self.recovery.requested != Draft::default()
            {
                ui.label(tr("Восстановление", "Recovery"));
                ui.horizontal(|ui| {
                    for (label, draft) in [
                        (tr("До изменений", "Before changes"), self.recovery.before),
                        (
                            tr("Последняя отправка", "Last sent"),
                            self.recovery.requested,
                        ),
                    ] {
                        if ui
                            .add_enabled(
                                draft != Draft::default(),
                                Button::new(label).min_size(vec2(197., 33.)),
                            )
                            .clicked()
                        {
                            selected = Some((label.to_owned(), draft));
                        }
                    }
                });
            }
            if let Some(e) = &self.recovery_error {
                ui.colored_label(
                    AMBER,
                    tr_format!("Резервная копия недоступна. {e}", "Backup unavailable. {e}"),
                );
            }
            ui.label(tr("Мои профили", "My profiles"));
            ScrollArea::vertical().max_height(150.).show(ui, |ui| {
                let mut delete = None;
                for (i, p) in self.profiles.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.add_sized([272., 35.], Button::new(&p.name)).clicked() {
                            selected = Some((p.name.clone(), p.settings));
                        }
                        if ui
                            .add_sized(
                                [120., 35.],
                                Button::new(if self.confirm == Some(i) {
                                    tr("Подтвердить", "Confirm")
                                } else {
                                    tr("Удалить", "Delete")
                                }),
                            )
                            .clicked()
                        {
                            if self.confirm == Some(i) {
                                delete = Some(i)
                            } else {
                                self.confirm = Some(i)
                            }
                        }
                    });
                }
                if let Some(i) = delete {
                    let mut list = self.profiles.clone();
                    list.remove(i);
                    match save(&list) {
                        Ok(()) => self.profiles = list,
                        Err(e) => self.save_error = Some(e),
                    }
                    self.confirm = None;
                }
            });
            if let Some((name, draft)) = selected {
                self.draft = self.live.as_ref().map(Live::values).unwrap_or_default();
                self.disconnected = Draft::default();
                self.draft.overlay(draft);
                self.split = self.draft.mouse.is_some_and(|s| s.x != s.y);
                self.message = tr_format!(
                    "«{name}» загружено для просмотра",
                    "Loaded “{name}” for review"
                );
                self.warning = false;
                self.name = if self.profiles.iter().any(|p| p.name == name) {
                    name
                } else {
                    String::new()
                };
                close = true;
            }
            ui.separator();
            ui.label(tr("Текущие параметры", "Current settings"));
            ui.add_sized(
                [410., 36.],
                TextEdit::singleline(&mut self.name)
                    .char_limit(26)
                    .hint_text(tr("Название профиля", "Profile name")),
            );
            let name = self.name.trim();
            let index = self.profiles.iter().position(|p| p.name == name);
            let enabled =
                !name.is_empty() && self.save_error.is_none() && self.draft != Draft::default();
            if let Some(e) = &self.save_error {
                ui.colored_label(AMBER, e);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        enabled,
                        Button::new(if index.is_some() {
                            tr("Обновить профиль", "Update profile")
                        } else {
                            tr("Сохранить профиль", "Save profile")
                        })
                        .min_size(vec2(205., 36.)),
                    )
                    .clicked()
                {
                    let mut list = self.profiles.clone();
                    let p = Profile {
                        name: name.into(),
                        settings: self.draft,
                    };
                    if let Some(i) = index {
                        list[i].settings.merge_available(p.settings)
                    } else {
                        list.push(p)
                    }
                    match save(&list) {
                        Ok(()) => {
                            self.profiles = list;
                            self.message =
                                tr_format!("Профиль «{name}» сохранён", "Saved profile “{name}”");
                            self.warning = false;
                            close = true
                        }
                        Err(e) => self.save_error = Some(e),
                    }
                }
                if ui
                    .add_sized([120., 36.], Button::new(tr("Закрыть", "Close")))
                    .clicked()
                {
                    close = true
                }
            });
        });
        if close || result.should_close() {
            self.modal = false;
            self.confirm = None;
        }
    }
    fn render(&mut self, ui: &mut Ui, o: Pos2, w: f32) {
        let p = ui.painter().clone();
        art::logo(&p, o + vec2(20., 40.));
        label(&p, o + vec2(51., 38.), "Orbit", 28., TEXT, true);
        let list = self.live.as_ref().and_then(|l| l.devices.as_ref().ok());
        let title = match list {
            Some(devices) => format!("{}  ·  {}", tr("Устройства", "Devices"), devices.len()),
            None => tr("Устройства", "Devices").to_owned(),
        };
        let accent = if list.is_some_and(|l| l.iter().any(|d| !d.managed && !d.is_virtual())) {
            LIME
        } else {
            BLUE
        };
        if button(
            ui,
            box_at(o, 141., 22., 148., 36.),
            &title,
            FILL,
            accent,
            true,
        ) {
            self.inventory = true;
            self.copied = false;
            self.run(Task::Read);
        }
        if button(
            ui,
            box_at(o, w - 406., 22., 60., 36.),
            tr("EN", "RU"),
            FILL,
            SOFT,
            self.pending.is_none(),
        ) {
            match crate::lang::switch() {
                Ok(()) => {
                    if let Some(tray) = self.tray {
                        tray.refresh_language();
                    }
                    self.run(Task::Read);
                }
                Err(e) => {
                    self.warning = true;
                    self.message = tr_format!(
                        "Не удалось сохранить язык. {e}",
                        "Could not save language. {e}"
                    );
                }
            }
        }
        let mut x = w;
        if let Some(t) = self.tray {
            x -= 90.;
            if button(
                ui,
                box_at(o, x, 22., 90., 36.),
                tr("В трей", "To tray"),
                FILL,
                SOFT,
                true,
            ) {
                t.hide()
            }
            x -= 10.;
        }
        if button(
            ui,
            box_at(o, x - 109., 22., 109., 36.),
            tr("Обновить", "Refresh"),
            FILL,
            SOFT,
            self.pending.is_none(),
        ) {
            self.run(Task::Scan)
        }
        if button(
            ui,
            box_at(o, x - 236., 22., 117., 36.),
            tr("Профили", "Profiles"),
            FILL,
            TEXT,
            self.pending.is_none(),
        ) {
            self.modal = true
        }
        let col = (w - 20.) * 0.5;
        let left = box_at(o, 0., 82., col, 565.);
        let right_card = left.translate(vec2(col + 20., 0.));
        let a = left.min + vec2(24., 154.);
        let b = right_card.min + vec2(24., 154.);
        let width = col - 48.;
        let old = self.live.as_ref().map(Live::values).unwrap_or_default();
        let mouse = self.live.as_ref().and_then(|l| l.mouse.as_ref().ok());
        let pending = self.live.is_none();
        let note = if pending {
            tr("Поиск устройства…", "Searching…")
        } else {
            tr("Нет связи", "Offline")
        };
        panels::header(
            ui,
            left,
            true,
            mouse.and_then(|m| m.battery),
            mouse
                .map(|m| match (m.usb, m.onboard) {
                    (true, true) => tr("USB   /   Встроенный профиль", "USB   /   Onboard profile"),
                    (true, false) => tr("USB   /   Программный режим", "USB   /   Software mode"),
                    (false, true) => tr(
                        "LIGHTSPEED   /   Встроенный профиль",
                        "LIGHTSPEED   /   Onboard profile",
                    ),
                    (false, false) => tr(
                        "LIGHTSPEED   /   Программный режим",
                        "LIGHTSPEED   /   Software mode",
                    ),
                })
                .unwrap_or(note),
            mouse.is_some(),
        );
        let hs = self.live.as_ref().and_then(|l| l.headset.as_ref().ok());
        panels::header(
            ui,
            right_card,
            false,
            hs.map(|h| h.battery),
            if hs.is_some() {
                "LIGHTSPEED"
            } else if old.audio.output.is_some() {
                tr("Только звук Windows", "Windows audio only")
            } else {
                note
            },
            hs.is_some(),
        );
        let mut cmd = None;
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            if self.pending.is_some() {
                ui.disable()
            }
            if let (Some(m), Some(s)) = (mouse, self.draft.mouse.as_mut()) {
                panels::mouse_body(ui, a, width, m, s, &mut self.split);
                if !m.onboard
                    && button(
                        ui,
                        box_at(a, 0., 346., width * 0.45, 42.),
                        tr("К памяти мыши", "Onboard mode"),
                        FILL,
                        SOFT,
                        self.pending.is_none(),
                    )
                {
                    cmd = Some(Task::Onboard)
                }
            } else {
                let why = self
                    .live
                    .as_ref()
                    .and_then(|l| l.mouse.as_ref().err())
                    .map(String::as_str)
                    .unwrap_or(tr("Читаю параметры сенсора…", "Reading sensor settings…"));
                panels::empty(
                    ui,
                    a,
                    if pending {
                        tr("Подключение", "Connecting")
                    } else {
                        tr("Мышь недоступна", "Mouse unavailable")
                    },
                    why,
                )
            }
            let edited = old.mouse != self.draft.mouse;
            let width_btn = if mouse.is_some_and(|m| !m.onboard) {
                width * 0.52
            } else {
                width
            };
            if button(
                ui,
                box_at(a, width - width_btn, 346., width_btn, 42.),
                if edited {
                    tr("Применить к мыши", "Apply to mouse")
                } else {
                    tr("Нет изменений", "No changes")
                },
                LIME,
                BG,
                edited && self.pending.is_none(),
            ) {
                cmd = self.draft.mouse.map(Task::Mouse)
            }
        });
        ui.scope_builder(UiBuilder::new().max_rect(right_card), |ui| {
            if self.pending.is_some() {
                ui.disable()
            }
            if !pending && (old.hardware != Default::default() || old.audio != Default::default()) {
                panels::sound(
                    ui,
                    b,
                    width,
                    &mut self.draft.audio,
                    &mut self.draft.hardware,
                    &mut self.eq,
                );
            } else {
                let why = self
                    .live
                    .as_ref()
                    .and_then(|l| l.headset.as_ref().err())
                    .map(String::as_str)
                    .unwrap_or(tr("Читаю параметры звука…", "Reading audio settings…"));
                panels::empty(
                    ui,
                    b,
                    if pending {
                        tr("Подключение", "Connecting")
                    } else {
                        tr("Гарнитура недоступна", "Headset unavailable")
                    },
                    why,
                );
            }
            let edited = self.draft.sound_changes(old) != Draft::default();
            if button(
                ui,
                box_at(b, 0., 346., width, 42.),
                if edited {
                    tr("Применить к гарнитуре", "Apply to headset")
                } else {
                    tr("Нет изменений", "No changes")
                },
                BLUE,
                BG,
                edited && self.pending.is_none(),
            ) {
                cmd = Some(Task::Sound {
                    draft: self.draft,
                    old,
                })
            }
        });
        if let Some(cmd) = cmd {
            self.run(cmd)
        }
        let dirty = self.draft != old;
        let message = if let Some(task) = self.pending {
            if !matches!(task, Task::Scan | Task::Read) {
                tr("Применяю и проверяю…", "Applying and verifying…")
            } else {
                tr("Читаю данные устройств…", "Reading devices…")
            }
        } else {
            self.message.as_str()
        };
        let ink = if self.pending.is_none() && self.warning {
            AMBER
        } else if self.pending.is_some() {
            BLUE
        } else {
            LIME
        };
        p.circle_filled(o + vec2(6., 678.), 3.8, ink);
        let clipped =
            p.with_clip_rect(box_at(o, 0., 652., w - 213., 50.).intersect(ui.clip_rect()));
        label(
            &clipped,
            o + vec2(18., 677.),
            message,
            13.,
            if ink == AMBER { ink } else { SOFT },
            false,
        );
        if dirty && self.pending.is_none() {
            if button(
                ui,
                box_at(o, w - 197., 661., 197., 32.),
                tr("Отменить правки", "Discard edits"),
                FILL,
                SOFT,
                true,
            ) {
                self.draft = old;
                self.disconnected = Draft::default();
                self.split = old.mouse.is_some_and(|s| s.x != s.y);
                self.message = tr("Правки отменены", "Edits discarded").into();
                self.warning = false;
            }
        } else {
            right(
                &p,
                o + vec2(w, 677.),
                tr("Автообновление  ·  60 с", "Auto-refresh  ·  60 s"),
                13.,
                MUTED,
            )
        }
    }
}
impl Orbit {
    pub fn update(&mut self, ctx: &Context) {
        let update = self.worker.latest.lock().unwrap().take();
        if let Some(update) = update {
            self.accept(update)
        }
        if !self.modal && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F5)) {
            self.run(if self.inventory {
                Task::Read
            } else {
                Task::Scan
            });
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = ui.available_width();
                        let content = (w - 48.).min(1140.);
                        let (r, _) = ui.allocate_exact_size(vec2(w, 707.), Sense::hover());
                        self.render(ui, r.min + vec2((w - content) / 2., 0.), content);
                    });
            });
        if self.modal {
            self.profiles(ctx)
        } else if self.inventory {
            self.devices(ctx)
        }
    }
    pub fn connection_changed(&self) {
        let _ = self.worker.tx.send(Task::Scan);
    }
    pub fn on_exit(&mut self) {
        if let Err(e) = self.worker.stop() {
            tray::notice(&tr_format!(
                "Ошибка при завершении работы. {e}",
                "Could not exit cleanly. {e}"
            ))
        }
        if let Some(t) = self.tray {
            t.remove()
        }
    }
}
fn refresh_draft(
    mut draft: Draft,
    old: Draft,
    original: Draft,
    task: Task,
    success: bool,
    disconnected: &mut Draft,
) -> Draft {
    let mut keep = draft.sound_changes(old);
    if draft.mouse != old.mouse {
        keep.mouse = draft.mouse
    }
    match task {
        _ if !success => {}
        Task::Mouse(_) | Task::Onboard => keep.mouse = None,
        Task::Sound { .. } => {
            keep = Draft {
                mouse: keep.mouse,
                ..Default::default()
            }
        }
        _ => {}
    }
    // Keep only edits across a temporary disconnect. Never draft a
    // change to a control the device is not currently exposing.
    disconnected.merge_available(keep);
    keep = *disconnected;
    if original.mouse.is_some() {
        disconnected.mouse = None
    }
    if original.audio.mic.is_some() {
        disconnected.audio.mic = None
    }
    if original.audio.output.is_some() {
        disconnected.audio.output = None
    }
    if original.hardware.eq.is_some() {
        disconnected.hardware.eq = None
    }
    if original.hardware.tone.is_some() {
        disconnected.hardware.tone = None
    }
    if original.hardware.sleep.is_some() {
        disconnected.hardware.sleep = None
    }
    if original.hardware.noise.is_some() {
        disconnected.hardware.noise = None
    }
    draft = original;
    keep.preserve_levels(old, original);
    draft.overlay(keep);

    draft
}
#[test]
fn rejected_changes_remain_editable() {
    let mut old = Draft::default();
    old.hardware.eq = Some([6, 4, 1, 6, 8]);
    old.mouse = Some(crate::mouse::Settings {
        x: 800,
        y: 800,
        hz: 1000,
        lift: 2,
    });
    let mut draft = old;
    draft.hardware.eq = Some([5, 4, 1, 6, 8]);
    draft.mouse.as_mut().unwrap().hz = 2000;
    for task in [
        Task::Sound { draft, old },
        Task::Mouse(draft.mouse.unwrap()),
    ] {
        assert_eq!(
            refresh_draft(draft, old, old, task, false, &mut Draft::default()),
            draft
        );
    }
}

#[test]
fn sleep_and_wake_keep_eq_edit_but_not_stale_timer() {
    let mut old = Draft::default();
    old.hardware.eq = Some([6, 4, 1, 6, 8]);
    old.hardware.sleep = Some(15);
    let mut draft = old;
    draft.hardware.eq = Some([5, 4, 1, 6, 8]);
    let mut held = Draft::default();
    let blank = Draft::default();
    assert_eq!(
        refresh_draft(draft, old, blank, Task::Scan, true, &mut held),
        blank
    );
    let mut awake = old;
    awake.hardware.sleep = Some(20);
    let restored = refresh_draft(blank, blank, awake, Task::Scan, true, &mut held);
    assert_eq!(restored.hardware.eq, draft.hardware.eq);
    assert_eq!(restored.hardware.sleep, Some(20));
    assert_eq!(held, blank)
}

#[test]
fn read_only_scans_preserve_manual_edits() {
    let mut before = Draft::default();
    before.hardware.eq = Some([0; 5]);
    before.hardware.sleep = Some(15);
    let mut pending = before;
    pending.hardware.eq = Some([2, 0, 1, 2, 0]);
    let mut current = before;
    current.hardware.sleep = Some(25);
    let after = refresh_draft(
        pending,
        before,
        current,
        Task::Read,
        true,
        &mut Draft::default(),
    );
    assert_eq!(after.hardware.eq, pending.hardware.eq);
    assert_eq!(after.hardware.sleep, current.hardware.sleep);
}
