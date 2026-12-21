use super::*;
use crate::{
    discovery::{Key, Kind},
    lighting::{Change, Paint, Status, Target},
};

#[derive(Default)]
pub(super) struct Drafts(Vec<(Target, Paint)>);
impl Drafts {
    pub fn edit(&mut self, s: Status, v: Paint) {
        self.0.retain(|(t, _)| *t != s.target);
        if v != s.initial() {
            self.0.push((s.target, v))
        }
    }
    pub fn value(&self, s: Status) -> Paint {
        self.0
            .iter()
            .find(|(t, _)| *t == s.target)
            .map(|(_, v)| *v)
            .unwrap_or_else(|| s.initial())
    }
    pub fn dirty(&self, s: Status) -> bool {
        self.value(s) != s.initial()
    }
    pub fn sync(&mut self, update: &Update) {
        let sent = match update.task {
            Task::Light(Change::Set(t, _) | Change::Release(t)) if update.result.is_ok() => Some(t),
            _ => None,
        };
        let present = update.live.extras();
        self.0.retain(|(target, paint)| {
            if Some(*target) == sent {
                return false;
            }
            !present
                .iter()
                .filter_map(|e| e.lighting)
                .any(|s| s.target == *target && s.initial() == *paint)
        })
    }
}
fn preview(p: &Painter, c: Pos2, color: Color32) {
    let pt = |x: f32, y: f32| c + vec2(x * 0.956 + y * 0.29, y * 0.956 - x * 0.29);
    let tile = |x: f32, y: f32, w: f32, h: f32, fill: Color32| {
        p.add(Shape::convex_polygon(
            vec![pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)],
            fill,
            Stroke::NONE,
        ));
    };
    tile(-108., -41., 216., 87., Color32::from_gray(10));
    tile(-108., -45., 216., 87., RAIL);
    tile(-107., -44., 214., 85., Color32::from_gray(40));
    let shine = Color32::from_gray(34).lerp_to_gamma(color, 0.58);
    for row in 0..6 {
        let y = -38. + row as f32 * 12. + if row > 0 { 4. } else { 0. };
        let mut x = -100.;
        let mut key = |span: f32| {
            let w = span * 12. - 1.6;
            tile(x, y, w, 11., shine);
            tile(x, y, w, 9.5, Color32::from_gray(63));
            tile(x + w / 2. - 1.5, y + 4., 3., 1.4, color);
            x += 12. * span;
        };
        let left = [1., 1., 1.5, 1.75, 2.25, 1.25][row];
        let count = [12, 12, 11, 11, 10, 0][row];
        key(left);
        if row == 5 {
            for w in [1.25, 1.25, 6.25, 1.25, 1.25, 1.5] {
                key(w)
            }
        } else {
            for _ in 0..count {
                key(1.)
            }
            key(14. - left - count as f32);
        }
        for col in 0..2 {
            if row == 3 || (row == 4 && col == 1) {
                continue;
            }
            let x = 74. + col as f32 * 13.;
            tile(x, y, 11., 11., shine);
            tile(x, y, 11., 9.5, Color32::from_gray(63));
            tile(x + 4., y + 4., 3., 1.4, color);
        }
    }
}

fn color(v: Paint) -> Color32 {
    let [r, g, b] = v.scaled();
    Color32::from_rgb(r, g, b)
}

fn controls(ui: &mut Ui, o: Pos2, w: f32, s: Status, paint: &mut Paint) {
    let p = ui.painter().clone();
    let ink = if paint.brightness > 12 && paint.rgb.iter().any(|v| *v >= 110) {
        color(*paint)
    } else {
        ACCENT
    };
    heading(&p, o + vec2(0., 228.), tr("Яркость", "Brightness"));
    right(
        &p,
        o + vec2(w, 228.),
        &format!("{}%", paint.brightness),
        15.,
        TEXT,
    );
    paint.brightness = rail(
        ui,
        box_at(o, 8., 247., w - 16., 25.),
        paint.brightness.into(),
        100,
        ink,
        false,
    ) as u8;
    line(&p, o, w, 293.);
    if s.target.mono {
        heading(
            &p,
            o + vec2(0., 328.),
            tr("Одноцветная подсветка", "Single-colour backlight"),
        );
        paragraph(
            &p,
            o + vec2(0., 357.),
            w.min(500.),
            tr(
                "Яркость регулируется в пределах уровня, заданного клавишами клавиатуры.",
                "Brightness is relative to the level set with the keyboard’s hardware controls.",
            ),
            SOFT,
        );
    } else {
        let [r, g, b] = paint.rgb;
        let prefix = if !s.target.uses_host() {
            ""
        } else if s.last == Some(*paint) {
            tr("Последний цвет   ", "Last sent   ")
        } else {
            tr("Предпросмотр   ", "Preview   ")
        };
        heading(&p, o + vec2(0., 320.), tr("Цвет клавиш", "Key colour"));
        right(
            &p,
            o + vec2(w, 320.),
            &format!("{prefix}#{r:02X}{g:02X}{b:02X}"),
            15.,
            SOFT,
        );
        let swatches = [
            [255, 255, 255],
            [255, 182, 89],
            [255, 110, 60],
            [250, 66, 79],
            [246, 82, 170],
            [156, 102, 255],
            [69, 131, 255],
            [76, 218, 250],
            [58, 222, 159],
            [168, 224, 69],
        ];
        let step = (w + 7.) / swatches.len() as f32;
        for (i, rgb) in swatches.into_iter().enumerate() {
            let r = box_at(o, step * i as f32, 348., step - 7., 31.);
            p.rect_filled(r.shrink(3.), 5., Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            let response = hit(ui, r);
            if response.clicked() {
                paint.rgb = rgb
            }
            if paint.rgb == rgb || response.hovered() || response.has_focus() {
                p.rect_stroke(r, 7., Stroke::new(1.5_f32, TEXT), StrokeKind::Inside);
            }
        }
        for (i, (channel, color)) in [
            ("R", Color32::from_rgb(255, 111, 102)),
            ("G", OK),
            ("B", Color32::from_rgb(112, 166, 255)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 407. + i as f32 * 39.;
            label(&p, o + vec2(0., y), channel, 14., color, true);
            let mut value = paint.rgb[i];
            value = rail(
                ui,
                box_at(o, 36., y - 13., w - 128., 26.),
                value.into(),
                255,
                color,
                false,
            ) as u8;
            ui.put(
                box_at(o, w - 66., y - 15., 66., 30.),
                DragValue::new(&mut value).range(0..=255),
            );
            paint.rgb[i] = value;
        }
    }
    line(&p, o, w, 519.);
    let note = if s.cleanup {
        tr(
            "Возврат управления не завершён. Повторите попытку.",
            "Release incomplete. Try again.",
        )
    } else if s.controlled() && !s.ours {
        tr(
            "Подсветка занята. Закройте другую программу и нажмите F5.",
            "Lighting is busy. Close the other app and press F5.",
        )
    } else if s.target.uses_host() {
        tr(
            "Через 5 минут простоя или при выходе подсветка вернётся под управление клавиатуры.",
            "The keyboard takes control again after five minutes of inactivity or when you quit.",
        )
    } else {
        tr(
            "Если клавиши не светятся, проверьте кнопку подсветки на клавиатуре.",
            "If the keys stay dark, check the backlight button on the keyboard.",
        )
    };
    paragraph(
        &p,
        o + vec2(0., 546.),
        w - if s.ours && s.target.uses_host() {
            212.
        } else {
            0.
        },
        note,
        SOFT,
    );
}

impl Hub {
    pub(super) fn extra(&mut self, ui: &mut Ui, o: Pos2, w: f32, key: Key) {
        let Some(d) = self.live.as_ref().and_then(|l| l.extra(key)) else {
            return;
        };
        let p = ui.painter().clone();
        let kind = match d.kind {
            Kind::Mouse => tr("МЫШЬ", "MOUSE"),
            Kind::Keyboard => tr("КЛАВИАТУРА", "KEYBOARD"),
            Kind::Receiver => tr("ПРИЁМНИК", "RECEIVER"),
            Kind::Headset => tr("АУДИО", "AUDIO"),
            _ => "LOGITECH HID",
        };
        label(&p, o + vec2(0., 26.), kind, 12., MUTED, true);
        let title = fit(
            &p,
            d.name,
            w - if d.lighting.is_some() { 255. } else { 0. },
            font(29., true),
        );
        label(&p, o + vec2(0., 61.), &title, 29., TEXT, true);
        if title != d.name {
            ui.interact(
                box_at(o, 0., 40., w - 245., 43.),
                ui.id().with("full-device"),
                Sense::hover(),
            )
            .on_hover_text(d.name);
        }
        let transport = if let Some(slot) = key.slot.filter(|s| *s != 255) {
            format!("USB   /   {:04X}   /   #{}", key.pid, slot)
        } else {
            format!("{}   /   046D:{:04X}", key.bus, key.pid)
        };
        p.circle_filled(o + vec2(5., 101.), 4., OK);
        label(&p, o + vec2(22., 100.), &transport, 14., SOFT, true);
        if let Some(b) = d.battery {
            art::battery(&p, o + vec2(203., 101.), b)
        }
        line(&p, o, w, 187.);
        let ready = self.pending.is_none();
        let Some(s) = d.lighting else {
            heading(
                &p,
                o + vec2(0., 227.),
                if key.slot.is_some() {
                    tr("Только чтение", "Read only")
                } else {
                    tr("Устройство обнаружено", "Device detected")
                },
            );
            let body = if d.kind == Kind::Receiver {
                tr("Включите устройство и нажмите F5. Если оно поддерживает HID++, здесь появятся его название и доступные данные.","Wake the paired device and press F5. Compatible HID++ devices can report a name and battery level.")
            } else {
                tr("Управление этой моделью недоступно. Для запроса поддержки скопируйте отчёт в разделе «Все устройства».","Controls are unavailable for this model. Use Copy report under All devices to request support.")
            };
            paragraph(&p, o + vec2(0., 255.), w.min(530.), body, SOFT);
            if button(
                ui,
                box_at(o, 0., 329., 196., 38.),
                tr("Все устройства", "All devices"),
                FILL,
                TEXT,
                ready,
            ) {
                self.go(Page::Devices)
            }
            return;
        };
        let before = self.lights.value(s);
        let mut paint = before;
        ui.scope_builder(
            UiBuilder::new().max_rect(box_at(o, 0., 200., w, 410.)),
            |ui| {
                if !ready {
                    ui.disable()
                }
                controls(ui, o, w, s, &mut paint)
            },
        );
        preview(&p, o + vec2(w - 127., 95.), color(paint));
        if before != paint {
            self.lights.edit(s, paint);
            self.message.clear();
            self.warning = false;
        }
        if s.target.uses_host()
            && s.ours
            && button(
                ui,
                box_at(o, w - 196., 542., 196., 37.),
                tr("Вернуть управление", "Release control"),
                FILL,
                SOFT,
                ready,
            )
        {
            self.run(Task::Light(Change::Release(s.target)));
        }
    }
    pub(super) fn light_actions(&mut self, ui: &mut Ui, o: Pos2, w: f32, h: f32, key: Key) {
        let Some(s) = self
            .live
            .as_ref()
            .and_then(|l| l.extra(key))
            .and_then(|d| d.lighting)
        else {
            return;
        };
        let ready = self.pending.is_none();
        let paint = self.lights.value(s);
        let y = h - 57.;
        if self.lights.dirty(s)
            && button(
                ui,
                box_at(o, w - 299., y, 135., 37.),
                tr("Сбросить", "Discard"),
                FILL,
                TEXT,
                ready,
            )
        {
            self.lights.edit(s, s.initial());
            self.feedback(Ok(()), tr("Правки отменены", "Edits discarded"));
        }
        if button(
            ui,
            box_at(o, w - 154., y, 154., 37.),
            tr("Применить", "Apply"),
            ACCENT,
            SIDE,
            ready && !s.cleanup && (!s.controlled() || s.ours),
        ) {
            self.run(Task::Light(Change::Set(s.target, paint)))
        }
    }
}
