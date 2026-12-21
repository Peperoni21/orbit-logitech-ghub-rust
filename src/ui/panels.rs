use super::*;
use crate::{
    audio, headset,
    mouse::{self, RATES},
};

pub(super) fn dpi_row(ui: &mut Ui, o: Pos2, w: f32, title: &str, v: &mut u16, steps: &[u16]) {
    if steps.is_empty() {
        return;
    }
    let mut tmp = *v;
    let r = box_at(o, w - 120., 0., 120., 34.);
    label(ui.painter(), o + vec2(0., 15.), title, 18., TEXT, true);
    let response = ui.put(
        r,
        DragValue::new(&mut tmp)
            .range(steps[0]..=steps[steps.len() - 1])
            .suffix(" DPI")
            .speed(5.)
            .update_while_editing(false),
    );
    if response.changed() {
        *v = mouse::nearest(steps, tmp)
    }
    response.on_hover_text(tr(
        "Введите значение или потяните в сторону",
        "Type a value or drag to adjust",
    ));
    // A logarithmic scale gives commonly used sensitivities more room.
    let start = steps[0] as f32;
    let span = (*steps.last().unwrap() as f32 / start).ln();
    if span <= 0. {
        return;
    }
    let rect = box_at(o, 8., 37., w - 16., 25.);
    let fraction = ((*v as f32 / start).ln() / span).clamp(0., 1.);
    let handle = rect.left_center() + vec2(rect.width() * fraction, 0.);
    let resp = ui
        .interact(rect, ui.next_auto_id(), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.skip_ahead_auto_ids(1);
    if let Some(at) = resp.interact_pointer_pos() {
        let x = ((at.x - rect.left()) / rect.width()).clamp(0., 1.);
        *v = mouse::nearest(steps, (start * (span * x).exp()).round() as u16)
    }
    if resp.has_focus() {
        let i = steps.partition_point(|n| *n < *v);
        let delta = ui.input(|s| {
            i32::from(s.key_pressed(Key::ArrowRight)) - i32::from(s.key_pressed(Key::ArrowLeft))
        });
        if delta != 0 {
            *v = steps[(i as i32 + delta).clamp(0, steps.len() as i32 - 1) as usize]
        }
    }
    let p = ui.painter();
    p.line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(3_f32, RAIL),
    );
    p.line_segment([rect.left_center(), handle], Stroke::new(3_f32, ACCENT));
    for n in [400., 800., 1200., 1600., 3200., 6400., 12800., 25600.] {
        let f = (n / start).ln() / span;
        if (0. ..=1.).contains(&f) {
            let x = rect.left() + rect.width() * f;
            p.vline(x, handle.y + 6. ..=handle.y + 10., Stroke::new(1_f32, RAIL));
        }
    }
    if resp.hovered() || resp.has_focus() {
        p.circle_filled(handle, 13., ACCENT.gamma_multiply(0.25));
    }
    p.circle_filled(handle, 7.5, TEXT);
    p.circle_stroke(handle, 7.5, Stroke::new(1_f32, SIDE));
}
pub(super) fn dpi_presets(ui: &mut Ui, o: Pos2, w: f32, value: &mut u16, steps: &[u16]) {
    let picks = [400, 800, 1200, 1600, 3200];
    if let Some(i) = group(
        ui,
        box_at(o, 0., 79., w, 36.),
        &["400", "800", "1200", "1600", "3200"],
        picks.iter().position(|&n| n == *value),
        ACCENT,
    ) {
        *value = mouse::nearest(steps, picks[i]);
    }
}
pub(super) fn polling(ui: &mut Ui, o: Pos2, w: f32, hz: &mut u16, rates: &[u16]) {
    let p = ui.painter().clone();
    line(&p, o, w, 145.);
    heading(&p, o + vec2(0., 174.), tr("Частота опроса", "Polling rate"));
    if *hz > 0 {
        let interval = 1000. / *hz as f32;
        right(
            &p,
            o + vec2(w, 174.),
            &tr_format!(
                "{} Гц   /   {interval} мс",
                "{} Hz   /   {interval} ms",
                *hz
            ),
            14.,
            SOFT,
        );
    }
    let strings: Vec<_> = rates.iter().map(|n| n.to_string()).collect();
    if !rates.is_empty() {
        if let Some(i) = group(
            ui,
            box_at(o, 0., 199., w, 38.),
            &strings.iter().map(String::as_str).collect::<Vec<_>>(),
            rates.iter().position(|n| *n == *hz),
            ACCENT,
        ) {
            *hz = rates[i]
        }
    } else {
        label(
            &p,
            o + vec2(0., 218.),
            tr("Изменение недоступно", "No selectable rates"),
            14.,
            MUTED,
            false,
        )
    }
    line(&p, o, w, 261.);
}
pub fn mouse_body(
    ui: &mut Ui,
    o: Pos2,
    w: f32,
    m: &mouse::Mouse,
    s: &mut mouse::Settings,
    split: &mut bool,
) -> bool {
    if button(
        ui,
        box_at(o, w - 252., 0., 122., 34.),
        if *split {
            tr("Связать оси", "Link axes")
        } else {
            tr("Разделить X / Y", "Split X / Y")
        },
        CARD,
        SOFT,
        true,
    ) {
        *split = !*split;
        if !*split {
            s.y = s.x
        }
    }
    dpi_row(
        ui,
        o,
        w,
        if *split {
            tr("Ось X", "X axis")
        } else {
            tr("Чувствительность", "Sensitivity")
        },
        &mut s.x,
        &m.steps,
    );
    if *split {
        dpi_row(
            ui,
            o + vec2(0., 69.),
            w,
            tr("Ось Y", "Y axis"),
            &mut s.y,
            &m.steps,
        );
    } else {
        dpi_presets(ui, o, w, &mut s.x, &m.steps);
        s.y = s.x;
    }
    let rates: Vec<_> = RATES
        .iter()
        .enumerate()
        .filter(|(i, _)| m.mask & (1 << i) != 0)
        .map(|(_, n)| *n)
        .collect();
    polling(ui, o, w, &mut s.hz, &rates);
    let p = ui.painter().clone();
    heading(
        &p,
        o + vec2(0., 289.),
        tr("Высота отрыва", "Lift-off distance"),
    );
    if let Some(i) = group(
        ui,
        box_at(o, 0., 313., w, 38.),
        &[
            tr("Низкая", "Low"),
            tr("Средняя", "Medium"),
            tr("Высокая", "High"),
        ],
        s.lift.checked_sub(1).map(usize::from),
        ACCENT,
    ) {
        s.lift = (i + 1) as u8
    }
    label(
        &p,
        o + vec2(0., 388.),
        if m.onboard {
            tr(
                "Изменения включат программный режим.",
                "Applying changes switches to software mode.",
            )
        } else {
            tr("Программный режим", "Software mode")
        },
        14.,
        SOFT,
        false,
    );
    !m.onboard
        && button(
            ui,
            box_at(o, w - 197., 372., 197., 33.),
            tr("К памяти мыши", "Use onboard mode"),
            CARD,
            SOFT,
            true,
        )
}
fn level(ui: &mut Ui, o: Pos2, w: f32, title: &str, l: &mut Option<audio::Level>, mic: bool) {
    let Some(l) = l else {
        label(ui.painter(), o + vec2(0., 11.), title, 15., MUTED, true);
        label(
            ui.painter(),
            o + vec2(0., 36.),
            if mic {
                tr(
                    "Включите микрофон PRO X 2 в параметрах Windows",
                    "Enable the PRO X 2 microphone in Windows settings",
                )
            } else {
                tr(
                    "Нет выхода PRO X 2 в Windows",
                    "No PRO X 2 output in Windows",
                )
            },
            13.,
            SOFT,
            false,
        );
        return;
    };
    let col = if l.muted { AMBER } else { ACCENT };
    label(ui.painter(), o + vec2(0., 11.), title, 15., TEXT, true);
    right(
        ui.painter(),
        o + vec2(w - 105., 11.),
        &format!("{}%", l.percent),
        14.,
        col,
    );
    if button(
        ui,
        box_at(o, w - 90., -2., 90., 27.),
        if l.muted {
            tr("Включить", "Unmute")
        } else {
            tr("Отключить", "Mute")
        },
        FILL,
        col,
        true,
    ) {
        l.muted = !l.muted
    }
    l.percent = rail(
        ui,
        box_at(o, 6., 26., w - 12., 24.),
        l.percent as i32,
        100,
        col,
        false,
    ) as u8;
}

pub fn sound(
    ui: &mut Ui,
    o: Pos2,
    w: f32,
    a: &mut audio::Audio,
    h: &mut headset::Settings,
    show_eq: &mut bool,
) {
    if let Some(i) = group(
        ui,
        box_at(o, 0., 0., w, 38.),
        &[
            tr("Звук и микрофон", "Audio and mic"),
            tr("Эквалайзер", "Equalizer"),
        ],
        Some(*show_eq as usize),
        ACCENT,
    ) {
        *show_eq = i == 1
    }
    if *show_eq {
        if let Some(eq) = h.eq.as_mut() {
            equalizer(ui, o + vec2(0., 62.), w, eq)
        } else {
            paragraph(
                ui.painter(),
                o + vec2(0., 140.),
                w,
                tr(
                    "Для эквалайзера подключите LIGHTSPEED.",
                    "Connect via LIGHTSPEED to use the equalizer.",
                ),
                SOFT,
            )
        }
        return;
    }
    level(
        ui,
        o + vec2(0., 70.),
        w,
        tr("Громкость", "Volume"),
        &mut a.output,
        false,
    );
    level(
        ui,
        o + vec2(0., 150.),
        w,
        tr("Микрофон", "Microphone"),
        &mut a.mic,
        true,
    );
    line(ui.painter(), o, w, 219.);
    if let Some(v) = h.tone.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 248.),
            tr("Свой голос в наушниках", "Sidetone"),
            15.,
            TEXT,
            true,
        );
        right(
            ui.painter(),
            o + vec2(w, 248.),
            &format!("{}%", v),
            14.,
            ACCENT,
        );
        *v = rail(
            ui,
            box_at(o, 6., 262., w - 12., 24.),
            *v as i32,
            100,
            ACCENT,
            false,
        ) as u8;
    } else {
        label(
            ui.painter(),
            o + vec2(0., 248.),
            tr(
                "Для настроек гарнитуры нужен LIGHTSPEED.",
                "Headset controls require LIGHTSPEED.",
            ),
            13.,
            SOFT,
            false,
        )
    }
    if let Some(v) = h.noise.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 318.),
            tr("Шумоподавление микрофона", "Microphone noise reduction"),
            15.,
            TEXT,
            true,
        );
        switch(ui, o + vec2(w, 318.), v, ACCENT);
    }
    if let Some(v) = h.sleep.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 375.),
            tr("Автовыключение", "Sleep timer"),
            15.,
            TEXT,
            true,
        );
        let r = box_at(o, w - 127., 359., 127., 32.);
        ui.put(
            r,
            DragValue::new(v).range(0..=255).custom_formatter(|n, _| {
                if n == 0. {
                    tr("Выкл.", "Off").to_owned()
                } else {
                    tr_format!("{} мин", "{} min", n as u8)
                }
            }),
        )
        .on_hover_text(tr(
            "Введите время в минутах. Ноль отключает таймер.",
            "Enter minutes. Zero disables the timer.",
        ));
    }
}

pub fn empty(ui: &mut Ui, o: Pos2, w: f32, reason: Option<&String>, is_mouse: bool) {
    let title = if reason.is_none() {
        tr("Идёт подключение…", "Connecting…")
    } else if is_mouse {
        tr("Разбудите мышь", "Wake your mouse")
    } else {
        tr("Включите гарнитуру", "Turn on your headset")
    };
    heading(ui.painter(), o + vec2(0., 43.), title);
    if let Some(msg) = reason {
        paragraph(ui.painter(), o + vec2(0., 72.), w, msg, SOFT);
        paragraph(ui.painter(),o+vec2(0.,169.),w,tr("Подключите приёмник LIGHTSPEED и нажмите F5. Если G HUB запущен, закройте его через меню в трее.","Connect the LIGHTSPEED receiver and press F5. If G HUB is running, quit it from its tray menu."),MUTED);
    }
}
fn equalizer(ui: &mut Ui, o: Pos2, w: f32, bands: &mut [i8; 5]) {
    let presets = [
        [0; 5],
        [4, 2, 0, -1, 0],
        [-2, 0, 3, 3, 1],
        [-2, -1, 2, 3, 2],
    ];
    if let Some(i) = group(
        ui,
        box_at(o, 0., 0., w, 36.),
        &[
            tr("Ровно", "Flat"),
            tr("Бас", "Bass"),
            tr("Речь", "Voice"),
            tr("Шаги", "Footsteps"),
        ],
        presets.iter().position(|a| a == bands),
        ACCENT,
    ) {
        *bands = presets[i]
    }

    let p = ui.painter().clone();
    let width = w - 42.;
    let dx = width / 5.;
    let base = o + vec2(42., 181.);
    for n in [-12, -6, 0, 6, 12] {
        let y = 181. - n as f32 * 8.;
        label(
            &p,
            o + vec2(1., y),
            &if n == 0 { "0".into() } else { format!("{n:+}") },
            13.,
            MUTED,
            false,
        );
        p.hline(
            base.x..=base.x + width,
            o.y + y,
            Stroke::new(1_f32, if n == 0 { RAIL } else { BORDER }),
        );
    }
    let mut pts = [Pos2::ZERO; 5];
    let mut hover = None;
    for (i, band) in bands.iter_mut().enumerate() {
        let x = (i as f32 + 0.5) * dx;
        let r = Rect::from_center_size(base + vec2(x, 0.), vec2(dx.min(76.), 211.));
        let resp = ui
            .interact(r, ui.next_auto_id(), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        ui.skip_ahead_auto_ids(1);
        if resp.hovered() || resp.has_focus() {
            hover = Some(i)
        }
        if let Some(at) = resp.interact_pointer_pos() {
            *band = ((base.y - at.y) / 8.).round().clamp(-12., 12.) as i8;
        }
        if resp.has_focus() {
            let delta = ui.input(|s| {
                i8::from(s.key_pressed(Key::ArrowUp)) - i8::from(s.key_pressed(Key::ArrowDown))
            });
            *band = band.saturating_add(delta).clamp(-12, 12);
        }
        if resp.double_clicked() {
            *band = 0
        }
        pts[i] = base + vec2(x, -8. * f32::from(*band));
        p.vline(
            pts[i].x,
            base.y - 96. ..=base.y + 96.,
            Stroke::new(1_f32, BORDER),
        );
    }
    // Smooth only between adjacent gain handles. This is a gain editor,
    // not a claim about the acoustic response of the headphones.
    let mut path = vec![pos2(base.x, pts[0].y)];
    for pair in pts.windows(2) {
        for i in 0..=32 {
            let t = i as f32 / 32.;
            path.push(pos2(
                lerp(pair[0].x..=pair[1].x, t),
                lerp(pair[0].y..=pair[1].y, t * t * (3. - 2. * t)),
            ));
        }
    }
    path.push(pos2(base.x + width, pts[4].y));
    let mut mesh = Mesh::default();
    for (i, at) in path.iter().enumerate() {
        mesh.colored_vertex(*at, ACCENT.gamma_multiply(0.16));
        mesh.colored_vertex(pos2(at.x, base.y + 96.), Color32::TRANSPARENT);
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::line(path, Stroke::new(2_f32, ACCENT)));
    for (i, name) in [
        tr("80 Гц", "80 Hz"),
        tr("240 Гц", "240 Hz"),
        tr("750 Гц", "750 Hz"),
        tr("2,2 кГц", "2.2 kHz"),
        tr("6,6 кГц", "6.6 kHz"),
    ]
    .iter()
    .enumerate()
    {
        let pt = pts[i];
        if hover == Some(i) {
            p.circle_filled(pt, 13., ACCENT.gamma_multiply(0.24));
        }
        p.circle_filled(pt, 6.5, TEXT);
        p.circle_stroke(pt, 6.5, Stroke::new(1_f32, BG));
        p.text(
            pos2(pt.x, o.y + 60.),
            Align2::CENTER_CENTER,
            format!("{:+}", bands[i]),
            font(15., true),
            ACCENT,
        );
        p.text(
            pos2(pt.x, o.y + 298.),
            Align2::CENTER_CENTER,
            name,
            font(14., true),
            TEXT,
        );
    }
    label(
        &p,
        o + vec2(0., 329.),
        tr(
            "±12 дБ   /   Двойной щелчок сбрасывает полосу",
            "±12 dB   /   Double-click a band to reset it",
        ),
        13.,
        MUTED,
        false,
    );
}
