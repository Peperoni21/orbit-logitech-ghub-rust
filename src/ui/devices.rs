use super::*;
use crate::discovery::{self, Device};

fn entry(ui: &mut Ui, device: &Device) {
    let (color, mode) = if device.managed {
        (OK, tr("Управление", "Controls"))
    } else if device.peers.is_empty() {
        (MUTED, tr("Обнаружено", "Detected"))
    } else {
        (ACCENT, tr("Только чтение", "Read only"))
    };
    Frame::NONE
        .fill(CARD)
        .corner_radius(6)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(device.category()).color(SOFT));
                ui.label(
                    RichText::new(format!("{}  ·  046D:{:04X}", device.bus, device.pid))
                        .color(MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(mode).strong().color(color));
                });
            });
            ui.add(Label::new(RichText::new(&device.name).size(18.).strong()).wrap());
            for peer in &device.peers {
                let prefix = if peer.slot == 255 {
                    String::new()
                } else {
                    format!("#{}    ", peer.slot)
                };
                let name = if peer.name == device.name {
                    String::new()
                } else {
                    peer.name.clone()
                };
                let charge = peer.battery.map(discovery::charge).unwrap_or_default();
                if !name.is_empty() || !charge.is_empty() {
                    ui.label(
                        RichText::new(format!("{prefix}{name}   {charge}").trim()).color(
                            if peer.battery.is_some_and(|b| b.pct <= 20 && !b.charging) {
                                AMBER
                            } else {
                                color
                            },
                        ),
                    );
                }
            }
        });
}

impl Hub {
    pub(super) fn devices(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32) {
        let p = ui.painter().clone();
        bar_title(
            ui,
            o,
            w,
            tr("Все устройства", "All devices"),
            tr(
                "Приёмник может быть подключён, даже если само устройство спит.",
                "Windows may still see a receiver while the paired device sleeps.",
            ),
        );
        let devices = self.live.as_ref().map(|l| l.devices.as_ref());
        let r = box_at(o, 0., 150., w, h - 317.);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            ScrollArea::vertical()
                .id_salt("inventory")
                .max_height(r.height())
                .show(ui, |ui| match devices {
                    None => {
                        ui.label(tr("Поиск…", "Searching…"));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(AMBER, e);
                    }
                    Some(Ok(list)) if list.is_empty() => {
                        ui.label(tr(
                            "Подключите Logitech по USB или через приёмник и нажмите F5.",
                            "Connect a Logitech device via USB or receiver and press F5.",
                        ));
                    }
                    Some(Ok(list)) => {
                        for device in list {
                            entry(ui, device)
                        }
                    }
                });
        });
        paragraph(
            &p,
            o + vec2(0., h - 140.),
            w - 225.,
            tr(
                "В отчёте нет серийных номеров, названий профилей или путей к файлам.",
                "The report omits serial numbers, profile names and file paths.",
            ),
            MUTED,
        );
        if button(
            ui,
            box_at(o, w - 206., h - 139., 206., 38.),
            if self.copied {
                tr("Скопировано", "Copied")
            } else {
                tr("Копировать отчёт", "Copy report")
            },
            FILL,
            TEXT,
            self.pending.is_none() && matches!(devices, Some(Ok(_))),
        ) {
            if let Some(Ok(list)) = devices {
                ui.ctx().copy_text(discovery::report(list));
                self.copied = true;
            }
        }
    }
}
