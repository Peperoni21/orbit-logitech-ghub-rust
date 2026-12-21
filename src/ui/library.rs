use super::*;

impl Hub {
    fn stage(&mut self, profile: Profile) {
        let current = self.live.as_ref().map(Live::values).unwrap_or_default();
        self.draft = current;
        self.disconnected = Draft::default();
        self.draft.overlay(profile.settings);
        self.split = self.draft.mouse.is_some_and(|s| s.x != s.y);
        self.warning = false;
        self.message = tr_format!(
            "Загружено для просмотра · {}",
            "Loaded for review · {}",
            profile.name
        );
        self.name = if self.profiles.iter().any(|p| p.name == profile.name) {
            profile.name
        } else {
            String::new()
        };
        if self.draft.mouse != current.mouse {
            self.go(Page::Mouse)
        } else if self.draft != current {
            self.eq = self.draft.hardware.eq != current.hardware.eq;
            self.go(Page::Headset)
        } else {
            self.feedback(
                Ok(()),
                tr(
                    "Нет отличий для подключённых устройств",
                    "No changes for connected devices",
                ),
            )
        }
    }
    fn save_library(&mut self, list: Vec<Profile>) {
        let result = save(&list);
        if result.is_ok() {
            self.profiles = list;
        }
        self.feedback(result, tr("Профили сохранены", "Profiles saved"));
        self.confirm = None;
    }
    pub(super) fn profiles(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let p = ui.painter().clone();
        bar_title(ui,o,w,tr("Профили","Profiles"),tr("Загрузите профиль, проверьте настройки и примените их отдельно к каждому устройству.","Load a profile to review the settings, then apply them to each device."));
        let current = self.live.as_ref().map(Live::values).unwrap_or_default();
        let radio = current.mouse.filter(|_| {
            self.live
                .as_ref()
                .is_some_and(|l| l.mouse.as_ref().is_ok_and(|m| !m.usb))
        });
        let ready = self.pending.is_none();
        let mut next = self.prefs;
        let mut hz = next.radio_hz.is_some();
        let mut eq = next.eq.is_some();
        heading(
            &p,
            o + vec2(0., 164.),
            tr(
                "Восстановление при подключении",
                "Restore on startup and reconnect",
            ),
        );
        let hz_name = next
            .radio_hz
            .map(|v| {
                tr_format!(
                    "Частота LIGHTSPEED   /   {v} Гц",
                    "LIGHTSPEED rate   /   {v} Hz"
                )
            })
            .unwrap_or(tr("Частота LIGHTSPEED", "LIGHTSPEED rate").into());
        for (i, (caption, active, flag)) in [
            (&hz_name[..], hz || radio.is_some(), &mut hz),
            (
                tr("Эквалайзер PRO X 2", "PRO X 2 equalizer"),
                eq || current.hardware.eq.is_some(),
                &mut eq,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 207. + 42. * i as f32;
            label(
                &p,
                o + vec2(0., y),
                caption,
                15.,
                if active { TEXT } else { MUTED },
                false,
            );
            ui.scope_builder(
                UiBuilder::new().max_rect(box_at(o, w - 50., y - 15., 50., 30.)),
                |ui| {
                    if !ready || !active {
                        ui.disable()
                    }
                    switch(ui, o + vec2(w, y), flag, ACCENT);
                },
            );
        }
        if hz != next.radio_hz.is_some() {
            next.radio_hz = radio.filter(|_| hz).map(|s| s.hz)
        }
        if eq != next.eq.is_some() {
            next.eq = current.hardware.eq.filter(|_| eq)
        }
        if next != self.prefs {
            self.run(Task::Remember(next))
        }
        line(&p, o, w, 280.);
        heading(&p, o + vec2(0., 317.), tr("История", "Recovery"));
        let mut selected = None;
        for (i, (title, settings)) in [
            (tr("До изменений", "Before changes"), self.recovery.before),
            (
                tr("Последняя отправка", "Last sent"),
                self.recovery.requested,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                box_at(o, w - 388. + 198. * i as f32, 300., 190., 36.),
                title,
                FILL,
                TEXT,
                ready && settings != Draft::default(),
            ) {
                selected = Some(Profile {
                    name: title.into(),
                    settings,
                })
            }
        }
        line(&p, o, w, 355.);
        heading(&p, o + vec2(0., 385.), tr("Мои профили", "My profiles"));
        let edit = box_at(o, 0., 411., w - 198., 40.);
        p.rect_filled(edit, 6., SIDE);
        ui.put(
            edit.shrink2(vec2(12., 6.)),
            TextEdit::singleline(&mut self.name)
                .frame(false)
                .vertical_align(Align::Center)
                .char_limit(26)
                .hint_text(tr("Название профиля", "Profile name")),
        );
        let name = self.name.trim();
        let index = self.profiles.iter().position(|p| p.name == name);
        if button(
            ui,
            box_at(o, w - 186., 411., 186., 40.),
            if index.is_some() {
                tr("Обновить профиль", "Update profile")
            } else {
                tr("Сохранить профиль", "Save profile")
            },
            ACCENT,
            SIDE,
            ready
                && !name.is_empty()
                && self.save_error.is_none()
                && self.draft != Draft::default(),
        ) {
            let mut list = self.profiles.clone();
            if let Some(i) = index {
                list[i].settings.merge_available(self.draft)
            } else {
                list.push(Profile {
                    name: name.into(),
                    settings: self.draft,
                })
            }
            self.save_library(list)
        }
        let mut delete = None;
        let rect = box_at(o, 0., 463., w, h - 551.);
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ScrollArea::vertical()
                .id_salt("saved-profiles")
                .max_height(rect.height())
                .show(ui, |ui| {
                    let err = self.save_error.as_ref().or(self.recovery_error.as_ref());
                    if let Some(err) = err {
                        ui.colored_label(AMBER, err);
                    }
                    if self.profiles.is_empty() {
                        ui.add_space(12.);
                        ui.colored_label(
                            MUTED,
                            tr(
                                "Сохраните текущие настройки под своим именем.",
                                "Save your current settings as a named profile.",
                            ),
                        );
                    }
                    for (i, item) in self.profiles.iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 12., 58.),
                            Sense::hover(),
                        );
                        let pos = r.left_center();
                        let p = ui.painter().clone();
                        let name_rect = box_at(pos, 0., -27., r.width() - 270., 54.);
                        let info = item
                            .settings
                            .mouse
                            .map(|m| {
                                tr_format!(
                                    "{} DPI    /    {} Гц",
                                    "{} DPI    /    {} Hz",
                                    m.x,
                                    m.hz
                                )
                            })
                            .unwrap_or_else(|| tr("Звук", "Audio").into());
                        label(
                            &p.with_clip_rect(name_rect.intersect(ui.clip_rect())),
                            pos + vec2(0., -10.),
                            &item.name,
                            16.,
                            TEXT,
                            true,
                        );
                        label(&p, pos + vec2(0., 12.), &info, 13., MUTED, false);
                        if button(
                            ui,
                            box_at(pos, r.width() - 260., -17., 122., 34.),
                            tr("Загрузить", "Load"),
                            FILL,
                            TEXT,
                            ready,
                        ) {
                            selected = Some(item.clone());
                        }
                        if button(
                            ui,
                            box_at(pos, r.width() - 130., -17., 130., 34.),
                            if self.confirm == Some(i) {
                                tr("Подтвердить", "Confirm")
                            } else {
                                tr("Удалить", "Delete")
                            },
                            CARD,
                            if self.confirm == Some(i) {
                                ACCENT
                            } else {
                                SOFT
                            },
                            ready,
                        ) {
                            if self.confirm == Some(i) {
                                delete = Some(i)
                            } else {
                                self.confirm = Some(i)
                            }
                        }
                        line(&p, r.min, r.width(), 57.);
                    }
                });
        });
        if let Some(profile) = selected {
            self.stage(profile)
        }
        if let Some(i) = delete {
            let mut list = self.profiles.clone();
            list.remove(i);
            self.save_library(list);
        }
    }
}
