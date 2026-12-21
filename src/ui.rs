use crate::lang::tr;
use crate::{
    control::*,
    tray::{self, Tray},
    Battery,
};
use egui::*;
mod art;
mod devices;
mod extra;
mod g403;
mod hardware;
mod layout;
mod library;
#[cfg(test)]
mod preview;
mod settings;
use crate::{diagnostics, options::Options, startup};
use art::Glyph;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Mouse,
    Hero,
    Headset,
    Devices,
    Extra(crate::discovery::Key),
    Settings,
}
mod panels;
mod widgets;
pub use art::icon;
use widgets::*;
const BG: Color32 = Color32::from_rgb(23, 23, 25);
const SIDE: Color32 = Color32::from_rgb(16, 16, 18);
const CARD: Color32 = Color32::from_rgb(32, 32, 35);
const FILL: Color32 = Color32::from_rgb(42, 42, 46);
const RAIL: Color32 = Color32::from_rgb(70, 70, 76);
const BORDER: Color32 = Color32::from_rgb(54, 54, 59);
const TEXT: Color32 = Color32::from_rgb(246, 246, 247);
const SOFT: Color32 = Color32::from_rgb(190, 190, 197);
const MUTED: Color32 = Color32::from_rgb(151, 151, 161);
const ACCENT: Color32 = Color32::from_rgb(255, 107, 64);
const OK: Color32 = Color32::from_rgb(113, 211, 162);
const AMBER: Color32 = Color32::from_rgb(255, 190, 104);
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
        s.visuals.widgets.inactive.bg_fill = FILL;
        s.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, SOFT);
        s.visuals.widgets.active.bg_stroke = Stroke::new(1_f32, ACCENT);
        s.visuals.widgets.inactive.fg_stroke = Stroke::new(1_f32, TEXT);
        s.visuals.extreme_bg_color = SIDE;
        s.visuals.panel_fill = BG;
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.widgets.inactive.weak_bg_fill = FILL;
        s.visuals.widgets.hovered.weak_bg_fill = RAIL;
        s.visuals.widgets.active.weak_bg_fill = RAIL;
        s.visuals.selection.bg_fill = Color32::from_rgb(143, 61, 38);
        s.visuals.widgets.inactive.corner_radius = 8.into();
        s.text_styles.insert(TextStyle::Button, font(14., true));
        s.text_styles.insert(TextStyle::Body, font(14., false));
        s.text_styles.insert(TextStyle::Monospace, font(14., true));
    });
}
pub struct Hub {
    worker: Worker,
    tray: Option<Tray>,
    live: Option<Live>,
    draft: Draft,
    hero_draft: Option<crate::hero::Values>,
    prefs: Preferences,
    recovery: Recovery,
    disconnected: Draft,
    held_mouse: Option<(crate::hidpp::Binding, crate::mouse::Settings)>,
    held_hero: Option<(
        crate::hidpp::Binding,
        crate::hero::Values,
        crate::hero::Values,
    )>,
    headset_binding: Option<crate::hidpp::Binding>,
    recovery_error: Option<String>,
    pending: Option<Task>,
    split: bool,
    eq: bool,
    page: Page,
    options: Options,
    options_error: Option<String>,
    login: crate::Res<startup::State>,
    images: [Option<TextureHandle>; 3],
    copied: bool,
    quick: library::Quick,
    lights: extra::Drafts,
    legacy_error: Option<String>,
    message: String,
    warning: bool,
}
impl Hub {
    pub fn start(ctx: &Context, win: std::sync::Arc<winit::window::Window>) -> Self {
        style(ctx);
        let tray = Tray::create(&win);
        let options = Options::load();
        let options_error = options.as_ref().err().cloned();
        let worker = Worker::start(win, tray);
        let recovery = Recovery::load();
        let recovery_error = recovery.as_ref().err().cloned();
        let data = load();
        let legacy_error = data.as_ref().err().cloned();
        let data = data.unwrap_or_default();
        let slots = crate::profiles::Library::open(&data, legacy_error.clone());
        Self {
            worker,
            tray,
            live: None,
            draft: Draft::default(),
            hero_draft: None,
            prefs: Preferences::default(),
            recovery: recovery.unwrap_or_default(),
            disconnected: Draft::default(),
            held_mouse: None,
            held_hero: None,
            headset_binding: None,
            recovery_error,
            pending: Some(Task::Scan),
            split: false,
            eq: false,
            page: Page::Devices,
            options: options.unwrap_or_default(),
            options_error,
            login: startup::state(),
            images: [None, None, None],
            copied: false,
            quick: library::Quick::new(slots, data),
            lights: Default::default(),
            legacy_error,
            message: String::new(),
            warning: false,
        }
    }
    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }
    fn run(&mut self, task: Task) {
        if self.pending.is_some() {
            return;
        }
        if matches!(
            task,
            Task::Mouse(..) | Task::Onboard(_) | Task::Sound { .. } | Task::Preset(..)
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
        let mut old = self.live.as_ref().map(Live::values).unwrap_or_default();
        let original = update.live.values();
        if let Some(Ok(m)) = self.live.as_ref().map(|l| &l.mouse) {
            self.held_mouse = Some((m.target, m.settings))
        }
        if let Ok(now) = &update.live.mouse {
            if let Some((id, before)) = self.held_mouse.take() {
                if id != now.target {
                    self.draft.mouse = None;
                    self.disconnected.mouse = None;
                } else if old.mouse.is_none() {
                    old.mouse = Some(before);
                    self.draft.mouse = self.disconnected.mouse.take();
                }
            }
        }
        if let Ok(h) = &update.live.headset {
            if self.headset_binding.is_some_and(|id| id != h.target) {
                self.draft.hardware = Default::default();
                self.disconnected.hardware = Default::default();
            }
            self.headset_binding = Some(h.target);
        }
        self.draft = refresh_draft(
            self.draft,
            old,
            original,
            update.task,
            update.result.is_ok(),
            &mut self.disconnected,
        );
        self.lights.sync(&update);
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
        let live = &update.live;
        self.sync_g403(
            live,
            matches!(update.task, Task::Hero(..)) && update.result.is_ok(),
        );

        // Re-select on the first scan or when the selected device disappears.
        // Leave the user's other pages alone during background refreshes.
        if match self.page {
            Page::Mouse => live.mouse.is_err(),
            Page::Headset => !live.has_headset(),
            Page::Hero => !live.has_hero(),
            Page::Devices => self.live.is_none(),
            Page::Extra(k) => live.extra(k).is_none(),
            Page::Settings => false,
        } {
            self.page = if live.mouse.is_ok() {
                Page::Mouse
            } else if live.has_hero() {
                Page::Hero
            } else if live.has_headset() {
                Page::Headset
            } else if let Some(extra) = live.extras().into_iter().find(|e| e.lighting.is_some()) {
                Page::Extra(extra.key)
            } else {
                Page::Devices
            };
        }
        let scanning = matches!(update.task, Task::Scan);
        self.live = Some(update.live);
        if scanning && self.pending.is_none() && update.result.is_ok() {
            return;
        }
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
                    Task::Light(crate::lighting::Change::Set(..)) => {
                        tr("Цвет отправлен на клавиатуру", "Colour sent to keyboard").into()
                    }
                    Task::Light(crate::lighting::Change::Release(_)) => tr(
                        "Подсветкой управляет клавиатура",
                        "Lighting returned to keyboard",
                    )
                    .into(),
                    Task::Remember(_) => tr(
                        "Параметры восстановления сохранены",
                        "Restore options saved",
                    )
                    .into(),
                    Task::Mouse(..) | Task::Hero(crate::hero::Change::Apply { .. }, _) => {
                        tr("Параметры мыши подтверждены", "Mouse settings confirmed").into()
                    }
                    Task::Onboard(_) | Task::Hero(crate::hero::Change::Onboard, _) => tr(
                        "Встроенный профиль восстановлен",
                        "Onboard profile restored",
                    )
                    .into(),
                    _ => tr("Изменения звука подтверждены", "Audio changes confirmed").into(),
                },
                Err(e) => tr_format!("{e} · проверьте значения", "{e} · check settings"),
            };
        }
        self.finish_slot(!self.warning);
        self.pending = None;
    }

    fn go(&mut self, page: Page) {
        self.quick.editor = None;
        self.page = page;
        if page == Page::Devices {
            self.copied = false;
        } else if page == Page::Settings {
            self.login = startup::state();
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let p = ui.painter().clone();
        let compact = h < 620.;
        let top = if compact { 102. } else { 133. };
        let row = if compact { 60. } else { 68. };
        let bottom = if compact { 101. } else { 150. };
        p.vline(o.x + w, o.y..=o.y + h, Stroke::new(1_f32, BORDER));
        art::logo(&p, o + vec2(27., if compact { 17. } else { 29. }));
        label(
            &p,
            o + vec2(28., top - 22.),
            tr("УСТРОЙСТВА", "DEVICES"),
            12.,
            MUTED,
            true,
        );
        let live = self.live.as_ref();
        let mouse = live.and_then(|l| l.mouse.as_ref().ok());
        let headset = live.and_then(|l| l.headset.as_ref().ok());
        let charge = |b: Option<Battery>| {
            if let Some(b) = b {
                if b.charging {
                    tr_format!("{}%   Зарядка", "{}%   Charging", b.pct)
                } else {
                    format!("{}%", b.pct)
                }
            } else {
                tr("Подключено", "Connected").to_string()
            }
        };
        let low = |b: Option<Battery>| b.is_some_and(|b| !b.charging && b.pct <= 20);
        let current = live.map(Live::values).unwrap_or_default();
        let mouse_battery = mouse.and_then(|m| m.battery);
        let headset_battery = headset.map(|m| m.battery);
        let devices = [
            (
                Page::Mouse,
                Glyph::Mouse,
                "SUPERLIGHT 2",
                mouse.is_some(),
                charge(mouse_battery),
                low(mouse_battery),
                self.draft.mouse != current.mouse,
            ),
            (
                Page::Hero,
                Glyph::Mouse,
                "G403 HERO",
                live.is_some_and(Live::has_hero),
                live.and_then(Live::hero).map_or_else(
                    || "USB".to_owned(),
                    |d| format!("USB   /   {} DPI", d.current.dpi),
                ),
                false,
                self.hero_dirty(),
            ),
            (
                Page::Headset,
                Glyph::Headset,
                "PRO X 2",
                live.is_some_and(Live::has_headset),
                if headset.is_none() {
                    tr("Аудио Windows", "Windows audio").to_owned()
                } else {
                    charge(headset_battery)
                },
                low(headset_battery),
                self.draft.sound_changes(current) != Draft::default(),
            ),
        ];
        let mut rows: Vec<_> = devices.into_iter().filter(|row| row.3).collect();
        if let Some(live) = live {
            for d in live.extras() {
                let glyph = match d.kind {
                    crate::discovery::Kind::Keyboard => Glyph::Keyboard,
                    crate::discovery::Kind::Mouse => Glyph::Mouse,
                    crate::discovery::Kind::Headset => Glyph::Headset,
                    _ => Glyph::Devices,
                };
                let sub = if d.battery.is_some() {
                    charge(d.battery)
                } else if let Some(slot) = d.key.slot.filter(|s| *s != 255) {
                    format!("{}  /  #{}", d.key.bus, slot)
                } else {
                    d.key.bus.to_owned()
                };
                let dirty = d.lighting.is_some_and(|s| self.lights.dirty(s));
                rows.push((
                    Page::Extra(d.key),
                    glyph,
                    d.name,
                    true,
                    sub,
                    low(d.battery),
                    dirty,
                ));
            }
        }
        let max_height = ((h - top - bottom - 128.) / row).floor().max(1.) * row;
        let list_h = (rows.len() as f32 * row).min(max_height);
        let overflow = rows.len() as f32 * row > max_height;
        if overflow {
            right(
                &p,
                o + vec2(w - 25., top - 22.),
                &rows.len().to_string(),
                12.,
                SOFT,
            )
        }
        let mut next = None;
        if !rows.is_empty() {
            ui.scope_builder(
                UiBuilder::new().max_rect(box_at(o, 8., top, w - 16., list_h)),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    if overflow {
                        let scroll = &mut ui.spacing_mut().scroll;
                        scroll.floating = false;
                        scroll.bar_width = 4.;
                        scroll.bar_inner_margin = 1.;
                        scroll.bar_outer_margin = 0.;
                    }
                    ScrollArea::vertical()
                        .id_salt("device-nav")
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .max_height(max_height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (page, icon, title, _, sub, alert, modified) in rows {
                                let (area, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), row),
                                    Sense::hover(),
                                );
                                if !ui.is_rect_visible(area) {
                                    continue;
                                }
                                let rect = box_at(area.min, 4., 0., area.width() - 8., row - 6.);
                                if nav_item(
                                    ui,
                                    rect,
                                    icon,
                                    title,
                                    Some((&sub, alert)),
                                    self.page == page,
                                ) {
                                    next = Some(page)
                                }
                                if modified {
                                    ui.painter().circle_filled(
                                        rect.right_center() - vec2(13., 0.),
                                        3.5,
                                        ACCENT,
                                    );
                                }
                            }
                        });
                },
            );
        }
        let y = top + list_h;
        line(&p, o + vec2(24., 0.), w - 48., y + 63.);
        for (page, icon, title, offset) in [
            (
                Page::Devices,
                Glyph::Devices,
                tr("Все устройства", "All devices"),
                5.,
            ),
            (
                Page::Settings,
                Glyph::Settings,
                tr("Настройки", "Settings"),
                76.,
            ),
        ] {
            if nav_item(
                ui,
                box_at(o, 12., y + offset, w - 24., 44.),
                icon,
                title,
                None,
                self.page == page,
            ) {
                next = Some(page)
            }
        }
        if let Some(page) = next {
            self.go(page)
        }
        let refresh = box_at(o, 12., h - bottom, w - 24., 42.);
        if nav_item(
            ui,
            refresh,
            Glyph::Refresh,
            tr("Обновить", "Refresh"),
            None,
            false,
        ) {
            self.refresh()
        }
        right(&p, refresh.right_center() - vec2(13., 0.), "F5", 12., MUTED);
        if self.has_tray()
            && nav_item(
                ui,
                box_at(o, 12., h - bottom + 45., w - 24., 42.),
                Glyph::Tray,
                tr("В трей", "Hide to tray"),
                None,
                false,
            )
            && !self.hide()
        {
            self.feedback(Err(tr("Трей недоступен", "Tray unavailable").into()), "");
        }
        if compact {
            return;
        }
        line(&p, o + vec2(24., 0.), w - 48., h - 51.);
        label(
            &p,
            o + vec2(29., h - 26.),
            concat!("R HUB    /    ", env!("CARGO_PKG_VERSION")),
            12.,
            MUTED,
            true,
        );
    }
    fn hide(&self) -> bool {
        self.tray.is_some_and(Tray::try_hide)
    }
    pub fn close_to_tray(&self) -> bool {
        self.options.close_to_tray && self.hide()
    }
    pub fn refresh(&mut self) {
        self.run(Task::Read);
    }
    fn device(&mut self, ui: &mut Ui, o: Pos2, w: f32) {
        let is_mouse = self.page == Page::Mouse;
        let old = self.live.as_ref().map(Live::values).unwrap_or_default();
        let mouse = self.live.as_ref().and_then(|l| l.mouse.as_ref().ok());
        let hs = self.live.as_ref().and_then(|l| l.headset.as_ref().ok());
        let battery = if is_mouse {
            mouse.and_then(|m| m.battery)
        } else {
            hs.map(|d| d.battery)
        };
        let online = if is_mouse {
            mouse.is_some()
        } else {
            hs.is_some()
        };
        let title = if is_mouse {
            "PRO X SUPERLIGHT 2"
        } else {
            "PRO X 2 LIGHTSPEED"
        };
        let label_type = if is_mouse {
            tr("МЫШЬ", "MOUSE")
        } else {
            tr("ГАРНИТУРА", "HEADSET")
        };
        let transport = if !online {
            if self.live.is_none() {
                tr("Поиск устройств…", "Searching…")
            } else if !is_mouse && old.audio.output.is_some() {
                tr("Только звук Windows", "Windows audio only")
            } else {
                tr("Нет связи", "Offline")
            }
        } else if is_mouse && mouse.is_some_and(|m| m.usb) {
            "USB"
        } else {
            "LIGHTSPEED"
        };
        let p = ui.painter().clone();
        let view = &mut self.images[usize::from(!is_mouse)];
        let image = view.get_or_insert_with(|| hardware::texture(ui.ctx(), is_mouse));
        hardware::draw(&p, o + vec2(w - 127., 94.), image, online);
        label(&p, o + vec2(0., 26.), label_type, 12., MUTED, true);
        label(
            &p,
            o + vec2(-1., 61.),
            title,
            if w < 640. { 29. } else { 33. },
            TEXT,
            true,
        );
        art::symbol(
            &p,
            o + vec2(8., 101.),
            Glyph::Signal,
            if online { OK } else { MUTED },
        );
        label(&p, o + vec2(27., 100.), transport, 14., SOFT, true);
        if let Some(b) = battery {
            p.vline(
                o.x + 151.,
                o.y + 92. ..=o.y + 110.,
                Stroke::new(1_f32, RAIL),
            );
            art::battery(&p, o + vec2(173., 101.), b);
        }
        line(&p, o, w, 187.);
        let a = o + vec2(0., 211.);
        let before_edit = self.draft;
        let mut onboard = false;
        ui.scope_builder(
            UiBuilder::new().max_rect(box_at(a, 0., 0., w, 416.)),
            |ui| {
                if self.pending.is_some() {
                    ui.disable()
                }
                if is_mouse {
                    if let (Some(m), Some(d)) = (mouse, self.draft.mouse.as_mut()) {
                        onboard = panels::mouse_body(ui, a, w, m, d, &mut self.split)
                    } else {
                        panels::empty(
                            ui,
                            a,
                            w,
                            self.live.as_ref().and_then(|l| l.mouse.as_ref().err()),
                            true,
                        )
                    }
                } else if old.hardware != Default::default() || old.audio != Default::default() {
                    panels::sound(
                        ui,
                        a,
                        w,
                        &mut self.draft.audio,
                        &mut self.draft.hardware,
                        &mut self.eq,
                    );
                } else {
                    panels::empty(
                        ui,
                        a,
                        w,
                        self.live.as_ref().and_then(|l| l.headset.as_ref().err()),
                        false,
                    )
                }
            },
        );
        if before_edit != self.draft {
            self.warning = false;
            self.message.clear();
        }
        if onboard {
            if let Some(Ok(m)) = self.live.as_ref().map(|l| &l.mouse) {
                self.run(Task::Onboard(m.target))
            }
        }
    }
    fn device_actions(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let is_mouse = self.page == Page::Mouse;
        let old = self.live.as_ref().map(Live::values).unwrap_or_default();
        let dirty = if is_mouse {
            old.mouse != self.draft.mouse
        } else {
            self.draft.sound_changes(old) != Draft::default()
        };
        let ready = self.pending.is_none() && dirty;
        let bottom = o + vec2(0., h - 57.);
        if dirty
            && button(
                ui,
                box_at(bottom, w - 299., 0., 135., 37.),
                tr("Сбросить", "Discard"),
                FILL,
                TEXT,
                ready,
            )
        {
            if is_mouse {
                self.draft.mouse = old.mouse;
                self.split = old.mouse.is_some_and(|m| m.x != m.y);
                self.disconnected.mouse = None;
            } else {
                self.draft.hardware = old.hardware;
                self.draft.audio = old.audio;
                self.disconnected = Draft {
                    mouse: self.disconnected.mouse,
                    ..Default::default()
                };
            }
            self.feedback(Ok(()), tr("Правки отменены", "Edits discarded"));
        }
        if button(
            ui,
            box_at(bottom, w - 154., 0., 154., 37.),
            tr("Применить", "Apply"),
            ACCENT,
            SIDE,
            ready,
        ) {
            if is_mouse {
                if let (Some(d), Some(Ok(m))) =
                    (self.draft.mouse, self.live.as_ref().map(|l| &l.mouse))
                {
                    self.run(Task::Mouse(d, m.target))
                }
            } else {
                self.run(Task::Sound {
                    target: self
                        .live
                        .as_ref()
                        .and_then(|l| l.headset.as_ref().ok())
                        .map(|h| h.target),
                    draft: self.draft,
                    old,
                })
            }
        }
    }
    fn feedback(&mut self, result: crate::Res<()>, ok: &str) {
        self.warning = result.is_err();
        self.message = result.err().unwrap_or_else(|| ok.to_owned())
    }
    fn status(&self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let pending = self.pending.is_some();
        let dirty = self.live.as_ref().is_some_and(|l| {
            l.extras()
                .iter()
                .filter_map(|e| e.lighting)
                .any(|s| self.lights.dirty(s))
        }) || self.hero_dirty()
            || self.draft != self.live.as_ref().map(Live::values).unwrap_or_default();
        let (msg, color) = match self.pending {
            Some(Task::Scan | Task::Read) => {
                (tr("Читаю данные устройств…", "Reading devices…"), SOFT)
            }
            Some(_) => (
                tr("Применяю и проверяю…", "Applying and verifying…"),
                ACCENT,
            ),
            None if self.warning => (self.message.as_str(), AMBER),
            None if dirty && self.message.is_empty() => {
                (tr("Есть изменения", "Unsaved edits"), ACCENT)
            }
            None if self.message.is_empty() => (tr("Настройки совпадают", "Settings match"), SOFT),
            None => (self.message.as_str(), SOFT),
        };
        let p = ui.painter();
        line(p, o, w, h - 76.);
        let pos = o + vec2(7., h - 39.);
        if self.warning || pending || dirty {
            p.circle_filled(pos, 3.8, if self.warning { AMBER } else { ACCENT });
        } else {
            art::symbol(p, pos, Glyph::Check, OK);
        }
        let available = if self.model().is_some() || self.page == Page::Headset {
            w - if dirty { 324. } else { 180. }
        } else {
            w
        };
        let area = box_at(pos, 16., -34., available - 25., 68.);
        let galley = p.layout(msg.to_string(), font(13., false), color, area.width());
        let at = pos2(
            area.left(),
            area.center().y - galley.size().y.min(area.height()) * 0.5,
        );
        p.with_clip_rect(area.intersect(ui.clip_rect()))
            .galley(at, galley, color);
        ui.interact(area, ui.id().with("full-message"), Sense::hover())
            .on_hover_text(msg);
    }
    pub fn update(&mut self, ctx: &Context) {
        let update = self
            .worker
            .latest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(update) = update {
            self.accept(update)
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F5)) {
            self.refresh()
        }
        self.workspace(ctx);
        self.profile_editor(ctx);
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
        keep.mouse = draft.mouse.map(|mut edit| {
            if let (Some(prior), Some(now)) = (old.mouse, original.mouse) {
                if edit.x == prior.x {
                    edit.x = now.x
                }
                if edit.y == prior.y {
                    edit.y = now.y
                }
                if edit.hz == prior.hz {
                    edit.hz = now.hz
                }
                if edit.lift == prior.lift {
                    edit.lift = now.lift
                }
            }
            edit
        })
    }
    match task {
        _ if !success => {}
        Task::Mouse(..) | Task::Onboard(_) => keep.mouse = None,
        Task::Preset(..) => keep.hardware = Default::default(),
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
        Task::Sound {
            draft,
            old,
            target: None,
        },
        Task::Mouse(
            draft.mouse.unwrap(),
            crate::hidpp::Binding::sample(crate::mouse::RADIO),
        ),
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
