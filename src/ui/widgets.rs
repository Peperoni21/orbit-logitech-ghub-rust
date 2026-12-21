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
        9.,
        if over {
            fill.lerp_to_gamma(Color32::WHITE, 0.12)
        } else if enabled {
            fill
        } else {
            FILL
        },
    );
    if resp.has_focus() {
        p.rect_stroke(r, 9., Stroke::new(1_f32, TEXT), StrokeKind::Inside);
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
    let w = (r.width() + 5.) / labels.len() as f32;
    let mut out = None;
    for (i, &name) in labels.iter().enumerate() {
        let sel = chosen == Some(i);
        if button(
            ui,
            box_at(r.min, i as f32 * w, 0., w - 5., r.height()),
            name,
            if sel {
                col.lerp_to_gamma(CARD, 0.81)
            } else {
                FILL
            },
            if sel { col } else { SOFT },
            true,
        ) {
            out = Some(i)
        }
    }
    out
}
pub fn rail(ui: &mut Ui, r: Rect, value: i32, max: i32, col: Color32, vertical: bool) -> i32 {
    let resp = ui
        .interact(r, ui.next_auto_id(), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.skip_ahead_auto_ids(1);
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
    let thickness: f32 = if vertical { 7. } else { 5. };
    p.line_segment([at(0.), at(1.)], Stroke::new(thickness, RAIL));
    p.line_segment(
        [at(if vertical { 0.5 } else { 0. }), pos],
        Stroke::new(thickness, col),
    );
    if resp.hovered() || resp.has_focus() {
        p.circle_filled(pos, 12., col.gamma_multiply(0.18));
    }
    p.circle_filled(pos, 7., col);
    p.circle_stroke(pos, 7., Stroke::new(1_f32, BG));
    v
}
