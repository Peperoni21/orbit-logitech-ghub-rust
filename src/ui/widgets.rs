use super::*;
pub fn box_at(o: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(o + vec2(x, y), vec2(w, h))
}
pub fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("strong".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn label(p: &Painter, at: Pos2, s: &str, size: f32, c: Color32, bold: bool) {
    p.text(at, Align2::LEFT_CENTER, s, font(size, bold), c);
}
pub fn right(p: &Painter, at: Pos2, s: &str, size: f32, c: Color32) {
    p.text(at, Align2::RIGHT_CENTER, s, font(size, true), c);
}
pub fn line(p: &Painter, o: Pos2, w: f32, y: f32) {
    p.hline(o.x..=o.x + w, o.y + y, Stroke::new(1_f32, BORDER));
}
pub fn button(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    fill: Color32,
    ink: Color32,
    enabled: bool,
) -> bool {
    let resp = ui.interact(
        r,
        ui.next_auto_id(),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    ui.skip_ahead_auto_ids(1);
    let over = enabled && (resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(
        r,
        6.,
        if over {
            fill.lerp_to_gamma(Color32::WHITE, 0.075)
        } else if enabled {
            fill
        } else {
            FILL
        },
    );
    if resp.has_focus() {
        p.rect_stroke(r, 6., Stroke::new(1_f32, TEXT), StrokeKind::Inside);
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        name,
        font(14., true),
        if enabled { ink } else { MUTED },
    );
    if over {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
    }
    enabled && resp.clicked()
}
pub fn switch(ui: &mut Ui, o: Pos2, v: &mut bool, col: Color32) {
    let r = box_at(o, -38., -11., 38., 22.);
    let resp = ui
        .interact(r, ui.next_auto_id(), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.skip_ahead_auto_ids(1);
    if resp.clicked() {
        *v = !*v
    }
    ui.painter()
        .rect_filled(r, 11., if *v { col } else { RAIL });
    ui.painter().circle_filled(
        r.center() + vec2(if *v { 8. } else { -8. }, 0.),
        8.,
        if *v { BG } else { TEXT },
    );
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(r, 11., Stroke::new(1_f32, TEXT), StrokeKind::Outside);
    }
}
pub fn group(
    ui: &mut Ui,
    r: Rect,
    labels: &[&str],
    chosen: Option<usize>,
    col: Color32,
) -> Option<usize> {
    let w = (r.width() + 6.) / labels.len() as f32;
    let mut out = None;
    for (i, &name) in labels.iter().enumerate() {
        let sel = chosen == Some(i);
        if button(
            ui,
            box_at(r.min, i as f32 * w, 0., w - 6., r.height()),
            name,
            if sel {
                col.lerp_to_gamma(BG, 0.84)
            } else {
                FILL
            },
            if sel { col } else { SOFT },
            true,
        ) {
            out = Some(i)
        }
        if sel {
            ui.painter().rect_stroke(
                box_at(r.min, i as f32 * w, 0., w - 6., r.height()),
                6.,
                Stroke::new(1.25_f32, col),
                StrokeKind::Inside,
            );
        }
    }
    out
}
pub fn rail(ui: &mut Ui, r: Rect, value: i32, max: i32, col: Color32, vertical: bool) -> i32 {
    let resp = ui
        .interact(r, ui.next_auto_id(), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.skip_ahead_auto_ids(1);
    let max = max.max(0);
    let mut v = value.clamp(0, max);
    let at = |x: f32| {
        if vertical {
            r.center_bottom() + vec2(0., -x * r.height())
        } else {
            r.left_center() + vec2(x * r.width(), 0.)
        }
    };
    if let Some(pos) = resp.interact_pointer_pos() {
        let fraction = if vertical {
            (r.bottom() - pos.y) / r.height()
        } else {
            (pos.x - r.left()) / r.width()
        };
        v = (fraction.clamp(0., 1.) * max as f32).round() as i32;
    }
    if resp.has_focus() {
        let delta = ui.input(|i| {
            i32::from(i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp))
                - i32::from(i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown))
        });
        v = (v + delta).clamp(0, max);
    }
    let pos = at(v as f32 / max.max(1) as f32);
    let p = ui.painter();
    let thickness: f32 = if vertical { 4. } else { 3. };
    p.line_segment([at(0.), at(1.)], Stroke::new(thickness, RAIL));
    p.line_segment(
        [at(if vertical { 0.5 } else { 0. }), pos],
        Stroke::new(thickness, col),
    );
    if resp.hovered() || resp.has_focus() {
        p.circle_filled(pos, 12., col.gamma_multiply(0.18));
    }
    p.circle_filled(pos, 7., TEXT);
    p.circle_stroke(pos, 7., Stroke::new(1_f32, BG));
    v
}

pub fn hit(ui: &mut Ui, r: Rect) -> Response {
    let response = ui
        .interact(r, ui.next_auto_id(), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.skip_ahead_auto_ids(1);
    response
}
pub fn heading(p: &Painter, o: Pos2, text: &str) {
    label(p, o, text, 18., TEXT, true);
}
pub fn paragraph(p: &Painter, o: Pos2, w: f32, text: &str, color: Color32) {
    let galley = p.layout(text.into(), font(14., false), color, w);
    p.galley(o, galley, color);
}
pub fn nav_item(
    ui: &mut Ui,
    r: Rect,
    icon: art::Glyph,
    title: &str,
    subtitle: Option<(&str, bool)>,
    active: bool,
) -> bool {
    let resp = hit(ui, r);
    let p = ui.painter();
    let hover = resp.hovered() || resp.has_focus();
    if active || hover {
        p.rect_filled(r, 7., if active { FILL } else { CARD });
    }
    let c = r.left_center();
    let ink = if active || hover { TEXT } else { SOFT };
    if active {
        p.rect_filled(box_at(c, 0., -13., 3., 26.), 2., ACCENT);
    }
    art::symbol(
        p,
        c + vec2(23., 0.),
        icon,
        if active { ACCENT } else { ink },
    );
    if let Some((subtitle, low)) = subtitle {
        let max = (r.width() - 62.).max(48.);
        let shortened = fit(p, title, max, font(15., true));
        label(p, c + vec2(46., -10.), &shortened, 15., ink, true);
        if shortened != title {
            resp.clone().on_hover_text(title);
        }
        label(
            p,
            c + vec2(46., 11.),
            subtitle,
            13.,
            if low {
                AMBER
            } else if active {
                SOFT
            } else {
                MUTED
            },
            false,
        );
    } else {
        label(p, c + vec2(46., -1.), title, 15., ink, true);
    }
    resp.clicked()
}
pub fn bar_title(ui: &mut Ui, o: Pos2, w: f32, name: &str, sub: &str) {
    label(ui.painter(), o + vec2(0., 54.), name, 31., TEXT, true);
    paragraph(ui.painter(), o + vec2(0., 85.), w, sub, SOFT);
    line(ui.painter(), o, w, 132.);
}

pub fn fit(p: &Painter, s: &str, width: f32, font: FontId) -> String {
    let fits = |t: &str| p.layout_no_wrap(t.into(), font.clone(), TEXT).size().x <= width;
    if fits(s) {
        return s.to_owned();
    }
    let mut name = String::new();
    for ch in s.chars() {
        name.push(ch);
        if !fits(&format!("{name}…")) {
            name.pop();
            break;
        }
    }
    format!("{}…", name.trim_end())
}
