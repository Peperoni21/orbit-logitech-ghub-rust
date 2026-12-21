use super::*;
use crate::{
    audio, headset,
    mouse::{self, RATES},
};

pub fn header(
    ui: &mut Ui,
    r: Rect,
    is_mouse: bool,
    b: Option<Battery>,
    status: &str,
    online: bool,
) {
    let p = ui.painter();
    let c = if is_mouse { LIME } else { BLUE };
    let o = r.min + vec2(24., 0.);
    p.rect(r, 20., CARD, Stroke::new(1_f32, BORDER), StrokeKind::Inside);
    p.rect_filled(
        box_at(r.min, 1., 1., r.width() - 2., 132.),
        CornerRadius {
            nw: 19,
            ne: 19,
            sw: 0,
            se: 0,
        },
        CARD.lerp_to_gamma(c, 0.038),
    );
    label(
        p,
        o + vec2(0., 25.),
        if is_mouse {
            "М Ы Ш Ь"
        } else {
            "Г А Р Н И Т У Р А"
        },
        11.,
        c,
        true,
    );
    label(
        p,
        o + vec2(0., 54.),
        if is_mouse {
            "PRO X SUPERLIGHT 2"
        } else {
            "PRO X 2 LIGHTSPEED"
        },
        23.,
        TEXT,
        true,
    );
    let dot = if online { c } else { MUTED };
    p.circle_filled(o + vec2(4., 88.), 3.8, dot);
    label(p, o + vec2(16., 87.), status, 13., SOFT, false);
    art::battery(p, o + vec2(0., 111.), b, c);
    art::device(p, pos2(r.right() - 89., r.top() + 66.), is_mouse, c);
    line(p, r.min + vec2(1., 0.), r.width() - 2., 133.);
}

fn dpi_row(ui: &mut Ui, o: Pos2, w: f32, title: &str, v: &mut u16, steps: &[u16]) {
    label(ui.painter(), o + vec2(0., 13.), title, 15., TEXT, true);
    let r = box_at(o, w - 115., -1., 115., 30.);
    ui.painter().rect_filled(r, 8., FILL);
    let mut tmp = *v;
    let test = ui.put(
        r,
        DragValue::new(&mut tmp)
            .range(100..=44000)
            .suffix(" DPI")
            .speed(5.)
            .update_while_editing(false),
    );
    if test.changed() {
        *v = mouse::nearest(steps, tmp)
    }
    test.on_hover_text("Нажмите для ввода числа или потяните в сторону");
    let index = steps
        .binary_search(v)
        .unwrap_or_else(|i| i.min(steps.len() - 1));
    let next = rail(
        ui,
        box_at(o, 6., 30., w - 12., 25.),
        index as i32,
        steps.len() as i32 - 1,
        LIME,
        false,
    );
    if next != index as i32 {
        *v = steps[next as usize]
    }
}
pub fn mouse_body(
    ui: &mut Ui,
    o: Pos2,
    w: f32,
    m: &mouse::Mouse,
    s: &mut mouse::Settings,
    split: &mut bool,
) {
    if button(
        ui,
        box_at(o, w - 205., 0., 80., 28.),
        if *split { "X и Y" } else { "X = Y" },
        FILL,
        LIME,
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
            "Ось X"
        } else {
            "Чувствительность"
        },
        &mut s.x,
        &m.steps,
    );
    if *split {
        dpi_row(ui, o + vec2(0., 59.), w, "Ось Y", &mut s.y, &m.steps)
    } else {
        let picks = [400, 800, 1200, 1600, 3200];
        if let Some(i) = group(
            ui,
            box_at(o, 0., 65., w, 32.),
            &["400", "800", "1200", "1600", "3200"],
            picks.iter().position(|&n| n == s.x),
            LIME,
        ) {
            s.x = mouse::nearest(&m.steps, picks[i])
        }
        s.y = s.x;
    }
    line(ui.painter(), o, w, 124.);
    label(
        ui.painter(),
        o + vec2(0., 149.),
        "Частота опроса",
        15.,
        TEXT,
        true,
    );
    right(
        ui.painter(),
        o + vec2(w, 149.),
        &format!("{} Гц", s.hz),
        15.,
        LIME,
    );
    let rates: Vec<_> = RATES
        .iter()
        .enumerate()
        .filter(|(i, _)| m.mask & (1 << i) != 0)
        .map(|(_, n)| *n)
        .collect();
    let strings: Vec<_> = rates.iter().map(|n| n.to_string()).collect();
    if !rates.is_empty() {
        if let Some(i) = group(
            ui,
            box_at(o, 0., 170., w, 34.),
            &strings.iter().map(String::as_str).collect::<Vec<_>>(),
            rates.iter().position(|n| *n == s.hz),
            LIME,
        ) {
            s.hz = rates[i]
        }
    }
    label(
        ui.painter(),
        o + vec2(0., 237.),
        "Высота отрыва",
        15.,
        TEXT,
        true,
    );
    if let Some(i) = group(
        ui,
        box_at(o, 0., 258., w, 34.),
        &["Низкая", "Средняя", "Высокая"],
        s.lift.checked_sub(1).map(usize::from),
        LIME,
    ) {
        s.lift = (i + 1) as u8
    }
    label(
        ui.painter(),
        o + vec2(0., 319.),
        "Изменения действуют в программном режиме.",
        13.,
        SOFT,
        false,
    );
}

fn level(ui: &mut Ui, o: Pos2, w: f32, title: &str, l: &mut Option<audio::Level>, mic: bool) {
    let Some(l) = l else {
        label(ui.painter(), o + vec2(0., 11.), title, 15., MUTED, true);
        label(
            ui.painter(),
            o + vec2(0., 36.),
            if mic {
                "Включите микрофон PRO X 2 в параметрах Windows"
            } else {
                "Нет выхода PRO X 2 в Windows"
            },
            13.,
            SOFT,
            false,
        );
        return;
    };
    let col = if l.muted { AMBER } else { BLUE };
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
            "Включить"
        } else {
            "Отключить"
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
        box_at(o, 0., 0., w, 33.),
        &["Звук и микрофон", "Эквалайзер"],
        Some(*show_eq as usize),
        BLUE,
    ) {
        *show_eq = i == 1
    }
    if *show_eq {
        if let Some(eq) = h.eq.as_mut() {
            equalizer(ui, o + vec2(0., 55.), w, eq)
        } else {
            empty(
                ui,
                o,
                "Эквалайзер недоступен",
                "Проверьте подключение LIGHTSPEED.",
            )
        }
        return;
    }
    level(ui, o + vec2(0., 54.), w, "Громкость", &mut a.output, false);
    level(ui, o + vec2(0., 117.), w, "Микрофон", &mut a.mic, true);
    line(ui.painter(), o, w, 178.);
    if let Some(v) = h.tone.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 201.),
            "Свой голос в наушниках",
            15.,
            TEXT,
            true,
        );
        right(
            ui.painter(),
            o + vec2(w, 201.),
            &format!("{}%", v),
            14.,
            BLUE,
        );
        *v = rail(
            ui,
            box_at(o, 6., 215., w - 12., 24.),
            *v as i32,
            100,
            BLUE,
            false,
        ) as u8;
    } else {
        label(
            ui.painter(),
            o + vec2(0., 208.),
            "Для настроек гарнитуры нужен LIGHTSPEED.",
            13.,
            SOFT,
            false,
        )
    }
    if let Some(v) = h.noise.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 260.),
            "Шумоподавление микрофона",
            15.,
            TEXT,
            true,
        );
        switch(ui, o + vec2(w, 260.), v, BLUE);
    }
    if let Some(v) = h.sleep.as_mut() {
        label(
            ui.painter(),
            o + vec2(0., 309.),
            "Автовыключение",
            15.,
            TEXT,
            true,
        );
        let r = box_at(o, w - 127., 293., 127., 32.);
        ui.put(
            r,
            DragValue::new(v)
                .range(0..=255)
                .suffix(" мин")
                .custom_formatter(|n, _| {
                    if n == 0. {
                        "Выкл.".to_owned()
                    } else {
                        format!("{}", n as u8)
                    }
                }),
        )
        .on_hover_text("Введите время в минутах. Ноль отключает таймер.");
    }
}

pub fn empty(ui: &mut Ui, o: Pos2, title: &str, body: &str) {
    label(ui.painter(), o + vec2(0., 107.), title, 20., TEXT, true);
    label(ui.painter(), o + vec2(0., 143.), body, 14., SOFT, false);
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
        box_at(o, 0., 0., w, 30.),
        &["Ровно", "Бас", "Речь", "Шаги"],
        presets.iter().position(|a| a == bands),
        BLUE,
    ) {
        *bands = presets[i]
    }
    for (i, name) in ["+12", "0", "−12"].iter().enumerate() {
        let y = 68. + i as f32 * 73.;
        label(ui.painter(), o + vec2(0., y), name, 12., MUTED, false);
        line(ui.painter(), o + vec2(31., 0.), w - 31., y);
    }
    for (i, &name) in ["80", "240", "750", "2,2 к", "6,6 к"].iter().enumerate() {
        let x = 28. + (w - 31.) * (i as f32 + 0.5) / 5.;
        let v = rail(
            ui,
            box_at(o, x - 19., 68., 38., 146.),
            bands[i] as i32 + 12,
            24,
            BLUE,
            true,
        ) - 12;
        bands[i] = v as i8;
        ui.painter().text(
            o + vec2(x, 47.),
            Align2::CENTER_CENTER,
            format!("{v:+}"),
            font(14., true),
            BLUE,
        );
        ui.painter().text(
            o + vec2(x, 239.),
            Align2::CENTER_CENTER,
            format!("{name} Гц"),
            font(13., true),
            TEXT,
        );
    }
    label(
        ui.painter(),
        o + vec2(0., 267.),
        "Усиление от −12 до +12 дБ  ·  активный слот",
        13.,
        SOFT,
        false,
    );
}
