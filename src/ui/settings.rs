use super::*;
use crate::{options::THRESHOLDS, startup::State};
fn row(p: &Painter, o: Pos2, w: f32, y: f32, title: &str, hint: &str) {
    label(p, o + vec2(0., y - 12.), title, 17., TEXT, true);
    label(p, o + vec2(0., y + 14.), hint, 13., MUTED, false);
    line(p, o, w, y + 45.);
}
impl Hub {
    pub(super) fn settings(&mut self, ui: &mut Ui, o: Pos2, w: f32, _h: f32) {
        let p = ui.painter().clone();
        bar_title(
            ui,
            o,
            w,
            tr("Настройки", "Settings"),
            tr(
                "Параметры R HUB сохраняются на этом компьютере.",
                "R HUB preferences are saved on this computer.",
            ),
        );
        let lan = crate::lang::english() as usize;
        row(
            &p,
            o,
            w,
            178.,
            tr("Язык", "Language"),
            tr("Интерфейс и меню в трее", "Interface and tray menu"),
        );
        if group(
            ui,
            box_at(o, w - 217., 160., 217., 36.),
            &["Русский", "English"],
            Some(lan),
            ACCENT,
        )
        .is_some_and(|i| i != lan)
        {
            match crate::lang::switch() {
                Ok(()) => {
                    if let Some(tray) = self.tray {
                        tray.refresh_language();
                    }
                    self.feedback(Ok(()), tr("Язык изменён", "Language changed"));
                    if self.pending.is_none() {
                        self.run(Task::Read)
                    }
                }
                Err(e) => self.feedback(Err(e), ""),
            }
        }
        let moved = self.login == Ok(State::Moved);
        row(
            &p,
            o,
            w,
            269.,
            tr("Запускать вместе с Windows", "Start with Windows"),
            if moved {
                tr(
                    "Файл перемещён. Обновите путь.",
                    "File moved. Update the startup path.",
                )
            } else {
                tr(
                    "При входе в систему сразу сворачивать в трей",
                    "Launch in the tray when you sign in",
                )
            },
        );
        if let Ok(state) = self.login {
            let mut active = state != State::Off;
            let old = active;
            switch(ui, o + vec2(w, 269.), &mut active, ACCENT);
            let rebind = moved
                && button(
                    ui,
                    box_at(o, w - 238., 253., 175., 32.),
                    tr("Обновить путь", "Update path"),
                    FILL,
                    TEXT,
                    true,
                );
            if active != old || rebind {
                let result = startup::set(active);
                if let Ok(new) = result {
                    self.login = Ok(new)
                }
                self.feedback(
                    result.map(|_| ()),
                    if active {
                        tr("Автозагрузка включена", "Start with Windows enabled")
                    } else {
                        tr("Автозагрузка отключена", "Start with Windows disabled")
                    },
                );
            }
        } else if let Err(e) = &self.login {
            paragraph(&p, o + vec2(w - 222., 240.), 222., e, AMBER);
        }
        let mut next = self.options;
        row(
            &p,
            o,
            w,
            360.,
            tr("Закрывать в трей", "Close to tray"),
            tr(
                "Для полного выхода выберите «Выйти» в трее",
                "Choose Quit in the tray menu to exit",
            ),
        );
        switch(ui, o + vec2(w, 360.), &mut next.close_to_tray, ACCENT);
        row(
            &p,
            o,
            w,
            451.,
            tr("Низкий заряд", "Low battery"),
            tr(
                "Порог уведомлений Windows",
                "Windows notification threshold",
            ),
        );
        let width = (w - 264.).min(355.);
        if let Some(i) = group(
            ui,
            box_at(o, w - width, 433., width, 36.),
            &[tr("Выкл.", "Off"), "5%", "10%", "15%", "20%"],
            THRESHOLDS.iter().position(|t| *t == next.low_battery),
            ACCENT,
        ) {
            next.low_battery = THRESHOLDS[i];
        }
        if next != self.options {
            let result = self.options_error.clone().map_or_else(|| next.save(), Err);
            if result.is_ok() {
                let alerts_updated = next.low_battery != self.options.low_battery;
                self.options = next;
                if alerts_updated {
                    self.run(Task::Read)
                }
            }
            self.feedback(result, tr("Настройки сохранены", "Settings saved"));
        }
        row(
            &p,
            o,
            w,
            542.,
            tr("Журнал событий", "Activity log"),
            tr(
                "Запуски, подключения, ошибки и выход",
                "Sessions, connections, errors and exits",
            ),
        );
        if button(
            ui,
            box_at(o, w - 174., 524., 174., 36.),
            tr("Открыть журнал", "Open log"),
            FILL,
            TEXT,
            true,
        ) {
            self.feedback(diagnostics::open(), tr("Журнал открыт", "Log opened"))
        }
        if let Some(e) = &self.options_error {
            label(&p, o + vec2(0., 610.), e, 14., AMBER, false);
        } else if self.prefs.eq.is_some() || self.prefs.radio_hz.is_some() {
            label(
                &p,
                o + vec2(0., 610.),
                tr("Автовосстановление", "Restore on reconnect"),
                14.,
                SOFT,
                true,
            );
            let mut next = self.prefs;
            let mut x = w;
            for (enabled, title, is_eq) in [
                (
                    next.eq.is_some(),
                    tr("Забыть EQ", "Disable EQ restore"),
                    true,
                ),
                (
                    next.radio_hz.is_some(),
                    tr("Забыть частоту", "Disable Hz restore"),
                    false,
                ),
            ] {
                if enabled {
                    x -= 174.;
                    if button(
                        ui,
                        box_at(o, x, 594., 174., 32.),
                        title,
                        FILL,
                        TEXT,
                        self.pending.is_none(),
                    ) {
                        if is_eq {
                            next.eq = None
                        } else {
                            next.radio_hz = None
                        }
                    }
                    x -= 10.;
                }
            }
            if next != self.prefs {
                self.run(Task::Remember(next))
            }
        } else {
            label(
                &p,
                o + vec2(0., 610.),
                "R HUB    /    Windows x64    /    GPL-3.0",
                13.,
                MUTED,
                false,
            );
        }
    }
}
