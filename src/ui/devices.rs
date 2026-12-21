use super::*;
use crate::discovery::{self, Device};

fn entry(ui: &mut Ui, device: &Device) {
    let (color, mode) = if device.managed {
        (LIME, tr("Управление", "Controls"))
    } else if device.peers.is_empty() {
        (MUTED, tr("Обнаружено", "Detected"))
    } else {
        (BLUE, tr("Только чтение", "Read only"))
    };
    Frame::NONE
        .fill(FILL)
        .corner_radius(12)
        .inner_margin(14)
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

impl Orbit {
    pub(super) fn devices(&mut self, ctx: &Context) {
        let mut close = false;
        let mut scan = false;
        let frame = Frame::window(&ctx.style())
            .inner_margin(22)
            .corner_radius(16);
        let modal = Modal::new(Id::new("device-list")).frame(frame);
        let result = modal.show(ctx, |ui| {
            ui.set_width(516.);
            ui.spacing_mut().item_spacing = vec2(9., 8.);
            ui.horizontal(|ui| {
                ui.heading(tr("Устройства Logitech", "Logitech devices"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.colored_label(MUTED, concat!("Orbit  ", env!("CARGO_PKG_VERSION")));
                });
            });
            ui.colored_label(SOFT, tr(
                "Приёмник может быть подключён, даже если само устройство спит. Управление доступно только для проверенных моделей.",
                "A receiver can stay connected while a device sleeps. Only verified models have controls."
            ));
            let devices = self.live.as_ref().map(|l| l.devices.as_ref());
            let height = (ctx.content_rect().height()-246.).clamp(110.,382.);
            ScrollArea::vertical().id_salt("inventory").max_height(height).show(ui, |ui| {
                match devices {
                    None => { ui.label(tr("Поиск…","Searching…")); }
                    Some(Err(e)) => { ui.colored_label(AMBER,e); }
                    Some(Ok(list)) if list.is_empty() => {
                        ui.label(tr(
                            "Windows не видит HID-устройств Logitech. Проверьте подключение.",
                            "Windows found no Logitech HID devices. Check the connection."
                        ));
                    }
                    Some(Ok(list)) => {
                        for device in list { entry(ui,device); }
                    }
                }
            });
            ui.separator();
            ui.colored_label(MUTED, tr(
                "Отчёт содержит только версию Orbit, типы подключения, общие идентификаторы моделей и сведения HID.",
                "The report includes only the Orbit version, connection types, product IDs and HID details."
            ));
            ui.horizontal(|ui| {
                let ready = self.pending.is_none();
                let text = if ready {
                    tr("Обновить  ·  F5","Refresh  ·  F5")
                } else {
                    tr("Поиск…","Scanning…")
                };
                scan = ui.add_enabled(ready, Button::new(text).min_size(vec2(140.,35.))).clicked();
                let text = if self.copied {
                    tr("Скопировано","Copied")
                } else {
                    tr("Копировать отчёт","Copy report")
                };
                let copy = Button::new(text).min_size(vec2(207.,35.));
                if ui.add_enabled(matches!(devices,Some(Ok(_))) && ready,copy).clicked() {
                    if let Some(Ok(list)) = devices {
                        ctx.copy_text(discovery::report(list));
                        self.copied = true;
                    }
                }
                close = ui.add_sized([144.,35.],Button::new(tr("Закрыть","Close"))).clicked();
            });
        });
        if scan {
            self.run(Task::Read)
        }
        if close || result.should_close() {
            self.inventory = false;
        }
    }
}
