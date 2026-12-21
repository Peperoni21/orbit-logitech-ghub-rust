use super::*;
use std::f32::consts::TAU;

fn ellipse(p: &Painter, c: Pos2, r: Vec2, angle: f32, color: Color32, width: f32) {
    let rot = emath::Rot2::from_angle(angle);
    let pts = (0..72)
        .map(|i| {
            let a = TAU * i as f32 / 72.;
            c + rot * vec2(a.cos() * r.x, a.sin() * r.y)
        })
        .collect();
    p.add(Shape::closed_line(pts, Stroke::new(width, color)));
}
pub fn logo(p: &Painter, c: Pos2) {
    p.circle_filled(c, 6., LIME);
    ellipse(p, c, vec2(20., 10.), -0.7, LIME, 2.);
    ellipse(p, c, vec2(14., 18.), 0.3, LIME.gamma_multiply(0.55), 1.6);
    p.circle_filled(c + vec2(12., -13.), 3.2, LIME);
}
pub fn icon() -> IconData {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let u = x as f32 - 31.5;
            let v = y as f32 - 31.5;
            let d = ((u * 0.77 - v * 0.64) / 30.).powi(2) + ((v * 0.77 + u * 0.64) / 15.).powi(2);
            let fill = if (d - 1.).abs() < 0.20
                || u * u + v * v < 90.
                || (u - 17.).powi(2) + (v + 20.).powi(2) < 25.
            {
                LIME
            } else if u * u + v * v < 998. {
                BG
            } else {
                Color32::TRANSPARENT
            };
            rgba.extend(fill.to_array());
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
pub fn device(p: &Painter, c: Pos2, mouse: bool, col: Color32) {
    for ix in -9..=9 {
        for iy in -5..=5 {
            let d = (ix * ix + iy * iy * 2) as f32;
            p.circle_filled(
                c + vec2(ix as f32 * 10., iy as f32 * 10.),
                0.95,
                col.gamma_multiply((0.31 - d * 0.0038).max(0.)),
            );
        }
    }
    for radius in [51., 62.] {
        ellipse(
            p,
            c,
            vec2(radius * 1.25, radius * 0.75),
            -0.46,
            col.gamma_multiply(0.21),
            1.1,
        )
    }
    let rot = emath::Rot2::from_angle(if mouse { 0.44 } else { -0.24 });
    let pt = |x, y| c + rot * vec2(x, y);
    let line = |pts: &[(f32, f32)], w: f32, color| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            Stroke::new(w, color),
        ));
    };
    let fill = |pts: &[(f32, f32)], base, ink, w: f32| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            base,
            Stroke::new(w, ink),
        ));
    };
    let dark = Color32::from_rgb(27, 31, 37);
    let shade = if mouse {
        Color32::from_rgb(45, 54, 46)
    } else {
        Color32::from_rgb(46, 48, 69)
    };
    if mouse {
        let outline = [
            (0., -48.),
            (12., -47.),
            (20., -44.),
            (25., -39.),
            (27., -32.),
            (28., -21.),
            (28., 20.),
            (27., 27.),
            (24., 35.),
            (18., 42.),
            (10., 46.),
            (0., 47.),
            (-10., 46.),
            (-18., 42.),
            (-24., 35.),
            (-27., 27.),
            (-28., 20.),
            (-28., -21.),
            (-27., -32.),
            (-25., -39.),
            (-20., -44.),
            (-12., -47.),
        ];
        fill(&outline, shade, col, 1.8);
        line(
            &[
                (-27., -8.),
                (-17., -6.),
                (-8., -6.),
                (0., -7.),
                (8., -6.),
                (17., -6.),
                (27., -8.),
            ],
            1.3,
            col,
        );
        line(&[(0., -47.), (0., -7.)], 1.4, col);
        line(
            &[(-27., -14.), (-25., 0.), (-26., 21.)],
            1.,
            col.gamma_multiply(0.6),
        );
        line(
            &[(27., -14.), (25., 0.), (26., 21.)],
            1.,
            col.gamma_multiply(0.6),
        );
        line(&[(-29., -10.), (-29., -1.)], 3., col);
        line(&[(-29., 2.), (-29., 10.)], 3., col);
        line(&[(0., -32.), (0., -20.)], 10., dark);
        line(&[(0., -32.), (0., -20.)], 6., col);
        for y in [-31., -28., -25., -22.] {
            line(&[(-2., y), (2., y)], 0.8, dark)
        }
        p.circle_filled(pt(0., -1.), 1.5, col);
        ellipse(p, pt(0., 24.), vec2(7., 4.), -0.3, col, 1.3);
        p.circle_filled(pt(0., 24.), 2., col);
    } else {
        let arch: Vec<_> = (0..=48)
            .map(|i| {
                let a = i as f32 * TAU / 96.;
                (38. * a.cos(), 1. - 43. * a.sin())
            })
            .collect();
        line(&arch, 11., col);
        line(&arch, 7.5, dark);
        line(&arch[6..43], 4., shade);
        for s in [-1., 1.] {
            let ear = |x: f32, y: f32| (x * s, y);
            line(&[ear(38., -5.), ear(39., 7.), ear(35., 23.)], 5., col);
            let points = |x: f32, y: f32, rx: f32, ry: f32| -> Vec<_> {
                (0..48)
                    .map(|i| {
                        let a = TAU * i as f32 / 48.;
                        ear(x + rx * a.cos() - 4. * a.sin(), y + ry * a.sin())
                    })
                    .collect()
            };
            fill(&points(26., 19., 12., 25.), dark, col, 1.5);
            fill(&points(34., 19., 13., 22.), shade, col, 1.8);
            fill(
                &points(36., 19., 8., 15.),
                dark,
                col.gamma_multiply(0.75),
                1.,
            );
            line(&[ear(36., 13.), ear(34., 24.)], 1.6, col);
        }
        let mic = [
            (-39., 29.),
            (-43., 38.),
            (-43., 44.),
            (-39., 48.),
            (-30., 49.),
            (-14., 48.),
        ];
        line(&mic, 2.4, col);
        line(&[(-20., 48.), (-10., 47.)], 6., col);
    }
}
pub fn battery(p: &Painter, o: Pos2, b: Option<Battery>, color: Color32) {
    let Some(b) = b else { return };
    let col = if b.pct <= 20 && !b.charging {
        AMBER
    } else {
        color
    };
    let rect = box_at(o, 0., -6., 24., 12.);
    p.rect_stroke(rect, 3., Stroke::new(1.3_f32, col), StrokeKind::Inside);
    p.rect_filled(box_at(o, 25., -2., 2., 4.), 1., col);
    p.rect_filled(box_at(o, 2.5, -3.5, b.pct as f32 * 0.19, 7.), 1., col);
    label(
        p,
        o + vec2(35., 0.),
        &format!(
            "{}%{}",
            b.pct,
            if b.charging {
                tr("  ·  Зарядка", "  ·  Charging")
            } else {
                ""
            }
        ),
        14.,
        col,
        true,
    );
}
