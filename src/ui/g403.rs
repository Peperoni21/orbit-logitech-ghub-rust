use super::*;
use crate::hero::{Change, Values};

impl Hub {
    pub(super) fn hero_dirty(&self) -> bool {
        self.hero_draft != self.live.as_ref().and_then(Live::hero).map(|d| d.current)
    }

    pub(super) fn sync_g403(&mut self, live: &Live, confirmed: bool) {
        if let Some((before, edit)) = self.live.as_ref().and_then(Live::hero).zip(self.hero_draft) {
            self.held_hero = Some((before.target, before.current, edit));
        }
        if confirmed {
            self.held_hero = None;
        }
        self.hero_draft = live.hero().map(|state| {
            let mut value = state.current;
            if !confirmed {
                if let Some((_, before, edit)) = self
                    .held_hero
                    .take()
                    .filter(|(id, _, _)| *id == state.target)
                {
                    if edit.dpi != before.dpi && state.steps.contains(&edit.dpi) {
                        value.dpi = edit.dpi
                    }
                    if edit.hz != before.hz
                        && value.hz.is_some()
                        && edit.hz.is_some_and(|hz| state.rates.contains(&hz))
                    {
                        value.hz = edit.hz;
                    }
                }
            }
            value
        });
    }

    pub(super) fn g403(&mut self, ui: &mut Ui, o: Pos2, w: f32) {
        let p = ui.painter().clone();
        let image = self.images[2].get_or_insert_with(|| hardware::wired_texture(ui.ctx()));
        hardware::draw(&p, o + vec2(w - 127., 94.), image, true);
        label(&p, o + vec2(0., 26.), tr("МЫШЬ", "MOUSE"), 12., MUTED, true);
        label(&p, o + vec2(-1., 61.), "G403 HERO", 33., TEXT, true);
        p.circle_filled(o + vec2(5., 101.), 4., OK);
        label(
            &p,
            o + vec2(22., 100.),
            "USB    /    046D:C08F",
            14.,
            SOFT,
            true,
        );
        line(&p, o, w, 187.);
        let ready = self.pending.is_none();
        let Some((state, draft)) = self
            .live
            .as_ref()
            .and_then(Live::hero)
            .zip(self.hero_draft.as_mut())
        else {
            heading(
                &p,
                o + vec2(0., 231.),
                tr("Мышь обнаружена", "Mouse detected"),
            );
            paragraph(&p,o+vec2(0.,257.),w.min(505.),tr(
                "Windows видит мышь, но R HUB пока не смог прочитать её настройки. Закройте G HUB, оставьте подключённой одну G403 HERO и нажмите F5.",
                "Windows sees your mouse, but R HUB could not read its settings. Close G HUB, connect just one G403 HERO and press F5."),SOFT);
            if button(
                ui,
                box_at(o, 0., 346., 202., 38.),
                tr("Повторить поиск", "Scan again"),
                FILL,
                TEXT,
                ready,
            ) {
                self.run(Task::Read)
            }
            return;
        };
        let before = state.current;
        let previous = *draft;
        let a = o + vec2(0., 211.);
        ui.scope_builder(
            UiBuilder::new().max_rect(box_at(a, 0., 0., w, 264.)),
            |ui| {
                if !ready {
                    ui.disable()
                }
                panels::dpi_row(
                    ui,
                    a,
                    w,
                    tr("Чувствительность", "Sensitivity"),
                    &mut draft.dpi,
                    &state.steps,
                );
                panels::dpi_presets(ui, a, w, &mut draft.dpi, &state.steps);
                if let Some(hz) = draft.hz.as_mut() {
                    panels::polling(ui, a, w, hz, &state.rates)
                } else {
                    line(&p, a, w, 145.);
                    paragraph(
                        &p,
                        a + vec2(0., 168.),
                        w,
                        tr("Частота опроса недоступна", "Polling rate unavailable"),
                        MUTED,
                    );
                }
            },
        );
        if *draft != previous {
            self.warning = false;
            self.message.clear();
        }
        let want: Values = *draft;
        let dirty = before != want;
        heading(
            &p,
            o + vec2(0., 504.),
            if state.onboard {
                tr("Встроенный профиль", "Onboard profile")
            } else {
                tr("Программный режим", "Software mode")
            },
        );
        paragraph(
            &p,
            o + vec2(0., 532.),
            w.min(530.),
            if state.onboard {
                tr(
            "Нажатие «Применить» включит программный режим. Встроенный профиль останется без изменений.",
            "Apply switches the mouse to software mode. Your onboard profile stays intact."
        )
            } else {
                tr(
            "Чтобы вернуть сохранённые в мыши настройки, переключитесь на встроенный профиль.",
            "Switch to the onboard profile to use the settings stored on the mouse."
        )
            },
            SOFT,
        );
        let target = state.target;
        if !state.onboard
            && button(
                ui,
                box_at(o, w - 197., 487., 197., 34.),
                tr("К памяти мыши", "Use onboard mode"),
                FILL,
                TEXT,
                ready && !dirty,
            )
        {
            self.run(Task::Hero(Change::Onboard, target));
        }
    }
    pub(super) fn hero_actions(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let Some((state, want)) = self.live.as_ref().and_then(Live::hero).zip(self.hero_draft)
        else {
            return;
        };
        let ready = self.pending.is_none();
        let before = state.current;
        let target = state.target;
        let dirty = before != want;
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
            self.hero_draft = Some(before);
            self.feedback(Ok(()), tr("Правки отменены", "Edits discarded"));
        }
        if button(
            ui,
            box_at(bottom, w - 154., 0., 154., 37.),
            tr("Применить", "Apply"),
            ACCENT,
            SIDE,
            ready && dirty,
        ) {
            self.run(Task::Hero(Change::Apply { before, want }, target))
        }
    }
}
