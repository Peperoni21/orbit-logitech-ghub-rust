use super::*;
use std::f32::consts::TAU;

pub use crate::brand::mark;
use crate::brand::{LEG, MARK};

pub fn icon() -> IconData {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            rgba.extend(crate::brand::pixel(x as f32, y as f32));
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
pub fn logo(p: &Painter, c: Pos2) {
    // Split the mark into convex facets for the software renderer.
    let pt = |[x, y]: [f32; 2]| c + vec2(x, y);
    for ids in [&[0, 1, 2, 9, 10][..], &[2, 3, 4, 8, 9], &[4, 5, 6, 7, 8]] {
        p.add(Shape::convex_polygon(
            ids.iter().map(|&i| pt(MARK[i])).collect(),
            ACCENT,
            Stroke::NONE,
        ));
    }
    p.add(Shape::convex_polygon(
        LEG.into_iter().map(pt).collect(),
        ACCENT,
        Stroke::NONE,
    ));
    // Custom, slanted HUB wordmark.
    let pt = |x: f32, y: f32| c + vec2(40. + x - y * 0.19, y + 3.);
    let stroke = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            Stroke::new(4.5_f32, TEXT),
        ))
    };
    for x in [2., 16., 50.] {
        stroke(&[(x, 0.), (x, 23.)]);
    }
    stroke(&[(2., 11.), (16., 11.)]);
    stroke(&[
        (25., 0.),
        (25., 17.),
        (26., 19.),
        (29., 21.),
        (36., 21.),
        (40., 18.),
        (40., 0.),
    ]);
    stroke(&[
        (49., 2.),
        (61., 2.),
        (64., 4.),
        (64., 9.),
        (61., 11.),
        (50., 11.),
    ]);
    stroke(&[(61., 11.), (65., 14.), (65., 18.), (62., 21.), (49., 21.)]);
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Mouse,
    Headset,
    Devices,
    Keyboard,
    Settings,
    Tray,
    Refresh,
    Check,
    Signal,
}
pub fn symbol(p: &Painter, center: Pos2, icon: Glyph, ink: Color32) {
    let pt = |x, y| center + vec2(x, y);
    let st = Stroke::new(1.65_f32, ink);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            st,
        ))
    };
    let rect =
        |x, y, w, h, r: f32| p.rect_stroke(box_at(center, x, y, w, h), r, st, StrokeKind::Middle);
    let arc = |a: f32, b: f32, r: f32| {
        p.add(Shape::line(
            (0..=32)
                .map(|i| {
                    let f = a + (b - a) * i as f32 / 32.;
                    pt(r * f.cos(), r * f.sin())
                })
                .collect(),
            st,
        ))
    };
    match icon {
        Glyph::Mouse => {
            rect(-7., -10., 14., 20., 7.);
            path(&[(0., -6.), (0., -2.)]);
        }
        Glyph::Headset => {
            arc(-TAU / 2., 0., 9.);
            rect(-9., -1., 4.5, 9., 2.);
            rect(4.5, -1., 4.5, 9., 2.);
        }
        Glyph::Devices => {
            for x in [-8., 2.] {
                for y in [-8., 2.] {
                    rect(x, y, 6., 6., 1.5);
                }
            }
        }
        Glyph::Keyboard => {
            rect(-10., -7., 20., 14., 2.);
            for a in -2..=2 {
                for b in 0..2 {
                    p.circle_filled(pt(a as f32 * 3.5, b as f32 * 3.5 - 3.7), 0.94, ink);
                }
            }
            path(&[(-4., 3.4), (4., 3.4)]);
        }
        Glyph::Settings => {
            for (x, y) in [(3., -6.), (-3., 0.), (3., 6.)] {
                path(&[(-9., y), (x - 2., y)]);
                path(&[(x + 2., y), (9., y)]);
                p.circle_stroke(pt(x, y), 2.1, st);
            }
        }
        Glyph::Tray => {
            path(&[(-8., 4.), (-8., 8.), (8., 8.), (8., 4.)]);
            path(&[(0., -9.), (0., 3.)]);
            path(&[(-5., -2.), (0., 3.), (5., -2.)]);
        }
        Glyph::Refresh => {
            arc(-2.87, -0.42, 8.);
            arc(0.27, 2.72, 8.);
            path(&[(8., -9.), (8., -3.), (2., -3.)]);
            path(&[(-8., 9.), (-8., 3.), (-2., 3.)]);
        }
        Glyph::Check => {
            path(&[(-6., 0.), (-2., 4.), (6., -4.)]);
        }
        Glyph::Signal => {
            for i in 0..4 {
                let x = -6. + i as f32 * 4.;
                path(&[(x, 5.), (x, 3. - i as f32 * 3.5)]);
            }
        }
    }
}
pub fn battery(p: &Painter, o: Pos2, b: Battery) {
    let ink = if b.pct <= 20 && !b.charging {
        AMBER
    } else {
        TEXT
    };
    p.rect_stroke(
        box_at(o, 0., -6., 24., 12.),
        3.,
        Stroke::new(1.3_f32, SOFT),
        StrokeKind::Inside,
    );
    p.rect_filled(box_at(o, 25., -2., 2., 4.), 1., SOFT);
    p.rect_filled(box_at(o, 2.5, -3.5, b.pct as f32 * 0.19, 7.), 1., ink);
    label(
        p,
        o + vec2(36., -1.),
        &format!(
            "{}%{}",
            b.pct,
            if b.charging {
                tr("   Заряжается", "   Charging")
            } else {
                ""
            }
        ),
        15.,
        ink,
        true,
    );
}
