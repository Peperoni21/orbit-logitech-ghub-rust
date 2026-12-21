use super::*;
use crate::discovery::{self, Device};

fn device_page(device: &Device, audio: bool) -> Page {
    if device.is_hero() {
        return Page::Hero;
    }
    if device.bus == "USB" && device.pid == crate::headset::RECEIVER && audio {
        return Page::Headset;
    }
    let Some(peer) = device.peers.first() else {
        return Page::Extra(device.key(None));
    };
    if peer.native && peer.kind == discovery::Kind::Mouse {
        Page::Mouse
    } else if peer.native && peer.kind == discovery::Kind::Headset {
        Page::Headset
    } else {
        Page::Extra(device.key(Some(peer.slot)))
    }
}

fn entry(ui: &mut Ui, device: &Device, audio: bool) -> Option<Page> {
    let mut selected = None;
    let (color, mode) = if device.managed {
        (OK, tr("Управление", "Controls"))
    } else if device.peers.is_empty() {
        (MUTED, tr("Обнаружено", "Detected"))
    } else {
        (ACCENT, tr("Только чтение", "Read only"))
    };
    let card = Frame::NONE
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
                    let text = RichText::new(format!("{prefix}{name}   {charge}").trim()).color(
                        if peer.battery.is_some_and(|b| b.pct <= 20 && !b.charging) {
                            AMBER
                        } else {
                            color
                        },
                    );
                    if device.peers.len() > 1 {
                        if ui
                            .add(Label::new(text).sense(Sense::click()))
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            selected = Some(if peer.native {
                                device_page(device, audio)
                            } else {
                                Page::Extra(device.key(Some(peer.slot)))
                            });
                        }
                    } else {
                        ui.label(text);
                    }
                }
            }
        })
        .response;
    if device.peers.len() <= 1 {
        let r = card
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if r.hovered() || r.has_focus() {
            ui.painter()
                .rect_stroke(r.rect, 6., Stroke::new(1_f32, ACCENT), StrokeKind::Inside);
        }
        if r.clicked() {
            selected = Some(device_page(device, audio))
        }
    }
    selected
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
                "Здесь показаны устройства Logitech и приёмники, которые видит Windows.",
                "Logitech devices and receivers detected by Windows.",
            ),
        );
        let mut next = None;
        let audio = self.live.as_ref().is_some_and(Live::has_headset);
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
                    Some(Ok(list)) if discovery::visible(list).next().is_none() => {
                        ui.set_width(r.width());
                        ui.vertical_centered(|ui| {
                            ui.add_space((r.height() * 0.5 - 62.).max(0.));
                            let (icon, _) = ui.allocate_exact_size(vec2(42., 42.), Sense::hover());
                            p.rect_filled(icon, 9., FILL);
                            art::symbol(&p, icon.center(), Glyph::Devices, SOFT);
                            ui.add_space(6.);
                            ui.label(
                                RichText::new(tr(
                                    "Нет подключённых устройств",
                                    "No devices connected",
                                ))
                                .size(19.)
                                .strong(),
                            );
                            ui.label(
                                RichText::new(tr(
                                    "Подключите устройство Logitech или USB-приёмник и нажмите F5.",
                                    "Connect a Logitech device or USB receiver and press F5.",
                                ))
                                .color(SOFT),
                            );
                        });
                    }
                    Some(Ok(list)) => {
                        for device in discovery::visible(list) {
                            if let Some(page) = entry(ui, device, audio) {
                                next = Some(page)
                            }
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
        if let Some(page) = next {
            self.go(page)
        }
    }
}
