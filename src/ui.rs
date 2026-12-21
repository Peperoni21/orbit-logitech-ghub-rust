use crate::lang::tr;
use crate::{
    control::*,
    tray::{self, Tray},
    Battery,
};
use egui::*;
mod art;
mod devices;
mod hardware;
mod library;
#[cfg(test)]
mod preview;
mod settings;
use crate::{diagnostics, options::Options, startup};
use art::Glyph;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Mouse,
    Headset,
    Devices,
    Profiles,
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
    prefs: Preferences,
    recovery: Recovery,
    disconnected: Draft,
    recovery_error: Option<String>,
    pending: Option<Task>,
    split: bool,
    eq: bool,
    page: Page,
    options: Options,
    options_error: Option<String>,
    login: crate::Res<startup::State>,
    images: [Option<TextureHandle>; 2],
    copied: bool,
    profiles: Vec<Profile>,
    name: String,
    save_error: Option<String>,
    message: String,
    warning: bool,
    confirm: Option<usize>,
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
            page: Page::Mouse,
            options: options.unwrap_or_default(),
            options_error,
            login: startup::state(),
            images: [None, None],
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
            && self.page == Page::Mouse
            && original.mouse.is_none()
            && (update.live.headset.is_ok() || original.audio.output.is_some())
        {
            self.page = Page::Headset;
        }
        if self.live.is_none()
            && self.page == Page::Mouse
            && original == Draft::default()
            && update
                .live
                .devices
                .as_ref()
                .is_ok_and(|list| list.iter().any(|d| !d.is_virtual()))
        {
            self.page = Page::Devices;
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

    fn go(&mut self, page: Page) {
        self.confirm = None;
        self.page = page;
        if page == Page::Devices {
            self.copied = false;
            self.run(Task::Read);
        } else if page == Page::Settings {
            self.login = startup::state();
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let p = ui.painter().clone();
        p.rect_filled(box_at(o, 0., 0., w, h), 0., SIDE);
        p.vline(o.x + w, o.y..=o.y + h, Stroke::new(1_f32, BORDER));
        art::logo(&p, o + vec2(27., 29.));
        label(
            &p,
            o + vec2(28., 111.),
            tr("УСТРОЙСТВА", "DEVICES"),
            12.,
            MUTED,
            true,
        );
        let live = self.live.as_ref();
        let mouse = live.and_then(|l| l.mouse.as_ref().ok());
        let headset = live.and_then(|l| l.headset.as_ref().ok());
        let charge = |b: Option<Battery>, connected: bool| {
            if let Some(b) = b {
                if b.charging {
                    tr_format!("{}%   Зарядка", "{}%   Charging", b.pct)
                } else {
                    format!("{}%", b.pct)
                }
            } else if connected {
                tr("Подключено", "Connected").to_string()
            } else if live.is_some() {
                tr("Нет связи", "Offline").to_string()
            } else {
                tr("Поиск…", "Searching…").to_string()
            }
        };
        let low = |b: Option<Battery>| b.is_some_and(|b| !b.charging && b.pct <= 20);
        let row = |y| box_at(o, 12., y, w - 24., 62.);
        let sub1 = charge(mouse.and_then(|m| m.battery), mouse.is_some());
        let sub2 = charge(headset.map(|m| m.battery), headset.is_some());
        let dirty = self
            .draft
            .sound_changes(live.map(Live::values).unwrap_or_default())
            != Draft::default();
        let edited = self.draft.mouse != live.and_then(|l| l.values().mouse);
        let menu = [
            (
                Page::Mouse,
                Glyph::Mouse,
                "SUPERLIGHT 2",
                Some((sub1.as_str(), low(mouse.and_then(|m| m.battery)))),
                row(133.),
                edited,
            ),
            (
                Page::Headset,
                Glyph::Headset,
                "PRO X 2",
                Some((sub2.as_str(), low(headset.map(|m| m.battery)))),
                row(201.),
                dirty,
            ),
            (
                Page::Devices,
                Glyph::Devices,
                tr("Все устройства", "All devices"),
                None,
                box_at(o, 12., 276., w - 24., 44.),
                false,
            ),
            (
                Page::Profiles,
                Glyph::Profiles,
                tr("Профили", "Profiles"),
                None,
                box_at(o, 12., 350., w - 24., 44.),
                false,
            ),
            (
                Page::Settings,
                Glyph::Settings,
                tr("Настройки", "Settings"),
                None,
                box_at(o, 12., 397., w - 24., 44.),
                false,
            ),
        ];
        line(&p, o + vec2(24., 0.), w - 48., 335.);
        for (page, icon, title, sub, rect, modified) in menu {
            if nav_item(ui, rect, icon, title, sub, self.page == page) {
                self.go(page)
            }
            if modified {
                p.circle_filled(rect.right_center() - vec2(13., 0.), 3.5, ACCENT);
            }
        }
        let refresh = box_at(o, 12., h - 150., w - 24., 42.);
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
                box_at(o, 12., h - 105., w - 24., 42.),
                Glyph::Tray,
                tr("В трей", "Hide to tray"),
                None,
                false,
            )
            && !self.hide()
        {
            self.feedback(Err(tr("Трей недоступен", "Tray unavailable").into()), "");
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
    fn refresh(&mut self) {
        self.run(if self.page == Page::Devices {
            Task::Read
        } else {
            Task::Scan
        });
    }
    fn device(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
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
        label(&p, o + vec2(0., 39.), label_type, 12., MUTED, true);
        label(
            &p,
            o + vec2(-1., 80.),
            title,
            if w < 640. { 29. } else { 33. },
            TEXT,
            true,
        );
        art::symbol(
            &p,
            o + vec2(8., 128.),
            Glyph::Signal,
            if online { OK } else { MUTED },
        );
        label(&p, o + vec2(27., 127.), transport, 14., SOFT, true);
        if let Some(b) = battery {
            p.vline(
                o.x + 151.,
                o.y + 119. ..=o.y + 137.,
                Stroke::new(1_f32, RAIL),
            );
            art::battery(&p, o + vec2(173., 128.), b);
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
            self.run(Task::Onboard)
        }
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
                if let Some(d) = self.draft.mouse {
                    self.run(Task::Mouse(d))
                }
            } else {
                self.run(Task::Sound {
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
        let dirty = self.draft != self.live.as_ref().map(Live::values).unwrap_or_default();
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
        let available = if matches!(self.page, Page::Headset | Page::Mouse) {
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
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let height = ui.available_height().max(708.);
                ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width().max(852.);
                        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                        let sidebar = if width < 940. { 204. } else { 224. };
                        self.sidebar(ui, area.min, sidebar, height);
                        let free = width - sidebar;
                        let w = (free - if width < 940. { 52. } else { 80. }).min(900.);
                        let o = area.min + vec2(sidebar + (free - w) / 2., 0.);
                        let h = height.min(820.);
                        match self.page {
                            Page::Mouse | Page::Headset => self.device(ui, o, w, h),
                            Page::Devices => self.devices(ui, o, w, h),
                            Page::Profiles => self.profiles(ui, o, w, h),
                            Page::Settings => self.settings(ui, o, w, h),
                        }
                        self.status(ui, o, w, h);
                    });
            });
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
