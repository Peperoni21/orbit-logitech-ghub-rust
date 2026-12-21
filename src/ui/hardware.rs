//! Original two-tone hardware illustrations. Rasterize once at 2x and
//! keep the textures across frames. No external files or render loop.
use super::*;

fn oval(x: f32, y: f32, w: f32, h: f32) -> f32 {
    (x / w).hypot(y / h)
}
fn capsule(x: f32, y: f32, r: f32, h: f32) -> bool {
    x.hypot((y.abs() - h).max(0.)) < r
}
fn mouse(u: f32, v: f32) -> Option<f32> {
    let x = 0.81 * u + 0.586 * v;
    let y = -0.586 * u + 0.81 * v;
    let h = 76.;
    let t = y / h;
    let width = 38.5 + 3. * t + 2. * (5. * t).sin() - 3. * (-t * t * 10.).exp();
    let a = x / width;
    let shell = a.abs().powf(2.4) + t.abs().powf(if t < 0. { 5.5 } else { 3.1 });
    if x < -31. && x > -39. && ((-17. ..-3.).contains(&y) || (-1. ..12.).contains(&y)) {
        return Some(if x < -37.5 { 146. } else { 57. });
    }
    if shell > 1. {
        return None;
    }
    let z = (1. - shell).sqrt();
    let mut l = 174. + 59. * z - 43. * a - 15. * t;
    if shell > 0.94 {
        l -= 37.
    }
    if shell > 0.993 {
        l += 32.
    }
    // Seam between the two paddles, rubber wheel and a pinhole indicator.
    let seam = -12. - 6. * a.abs().powi(3);
    if (y - seam).abs() < 0.85 || (x.abs() < 0.9 && y < seam) {
        return Some(44.);
    }
    if y < seam {
        l -= 8. * (1. - (a.abs() - 0.47).abs() * 3.).max(0.);
        if capsule(x, y + 47., 4.7, 9.) {
            return Some(40. + (y * 3.1).cos() * 13. + (1. - x.abs() / 5.) * 40.);
        }
        if capsule(x, y + 47., 6., 11.) {
            return Some(29.);
        }
        if capsule(x, y + 47., 7.4, 11.) {
            return Some(135.);
        }
        if capsule(x, y + 47., 9., 11.) {
            return Some(240.);
        }
    }

    if x.hypot(y + 4.) < 1.6 {
        return Some(105.);
    }
    if art::mark(x * 1.95 + 15., (y - 37.) * 1.95 + 14.) {
        return Some(119. - x * 1.5);
    }
    if y > seam && a.abs() > 0.93 && y < 35. {
        l -= 32.
    }
    Some(l)
}

fn headset(u: f32, v: f32) -> Option<f32> {
    let x = 0.97 * u - 0.243 * v - 5.;
    let y = 0.243 * u + 0.97 * v + 8.;
    let mut l = None;
    // Headband and the padded inner band.
    let r = oval(x, (y + 4.).min(0.), 61., 63.);
    if (0.78..=1.1).contains(&r) && y < 20. {
        l = Some(if r > 1.065 {
            196. - x * 0.7
        } else if r > 0.965 {
            90. + 65. * (r - 1.) * 7. - x * 0.75
        } else if r > 0.925 {
            28.
        } else {
            47. + (r - 0.78) * 350. - x * 0.35
        });
        if y > -7. && r < 0.92 {
            l = None
        }
        if y > -20. && y < -8. && r > 0.92 {
            l = Some(194. - x * 0.55)
        }
    }
    // Far ear cushion.
    let a = x + 44. + (y - 30.) * 0.16;
    let b = y - 31.;
    let q = oval(a, b, 26., 39.);
    if q < 1. {
        l = Some(if a < -12. {
            195. - q * 42.
        } else {
            38. + 65. * (1. - q).sqrt()
        })
    }
    let q = oval(a - 9., b, 19., 36.);
    if q < 1. {
        l = Some(28. + 70. * (1. - q).sqrt() - b * 0.31)
    }
    if oval(a - 9., b, 11., 24.) < 1. {
        l = Some(19. + b * 0.15)
    }
    // Near cup. Layered gasket, cast frame, machined plate and radial brushing.
    let a = x - 42. - (y - 30.) * 0.12;
    let b = y - 33.;
    let pad = oval(a + 14., b, 24., 42.);
    if pad < 1. {
        l = Some(39. + 49. * (1. - pad).sqrt() - b * 0.45)
    }
    let q = oval(a, b, 28., 40.);
    if q < 1. {
        l = Some(165. + 75. * (1. - q).sqrt() - b * 0.66)
    }
    let q = oval(a - 5., b, 22., 32.);
    if q < 1. {
        let theta = b.atan2((a - 5.) * 1.4);
        l = Some(if q > 0.95 {
            57.
        } else if q > 0.88 {
            222. - b * 1.5
        } else if q > 0.82 {
            103. + 51. * theta.sin()
        } else {
            131. + 73. * (theta * 2. + 1.9).sin() + 6. * (q * 128.).sin() - b * 0.9
        });
        if art::mark((a - 5.) * 2.35 + 15., b * 1.75 + 15.) {
            l = Some(50.)
        }
    }
    let fork = oval(a - 8., b + 10., 26., 24.);
    if (0.92..1.07).contains(&fork) && b < -10. {
        l = Some(if fork < 0.95 { 52. } else { 188. - a * 1.5 })
    }
    if (a + 18.).hypot(b + 10.) < 4. {
        l = Some(104.)
    }
    if (-49. ..31.).contains(&x) {
        let curve = 54. + (31. - x) * 0.46 - (31. - x).powi(2) * 0.003;
        if (y - curve).abs() < 1.9 {
            l = Some(138.)
        }
    }
    if capsule(y - 71., x + 47., 4.6, 6.) {
        l = Some(65. - (y - 71.) * 6.)
    }
    l
}

// Asymmetric, graphite shell with a DPI button and braided cable.
fn wired(u: f32, v: f32) -> Option<f32> {
    let x = 0.81 * u + 0.586 * (v - 6.);
    let y = -0.586 * u + 0.81 * (v - 6.);
    if y < -71. {
        let t = -y - 71.;
        let d = (x - 0.017 * t * t).abs();
        if t < 9. && d < 4. {
            return Some(76. - d * 11.);
        }
        if d < 2.6 {
            return Some(126. - d * 21. + (t * 3.).cos() * 11.);
        }
        return None;
    }
    let t = y / 73.;
    let offset = 2. + 3.5 * t + 1.5 * (t * 3.).sin();
    let a = (x - offset) / (39. + 3. * t + 2. * (t * 5.).sin() - 3. * (-t * t * 10.).exp());
    let shell = a.abs().powf(2.6) + t.abs().powf(if t < 0. { 5.5 } else { 2.9 });
    if x < -31. && x > -40. && ((-24. ..-8.).contains(&y) || (-6. ..9.).contains(&y)) {
        return Some(if x < -38. { 140. } else { 38. });
    }
    if shell > 1. {
        return None;
    }
    if capsule(x, y + 43., 5., 8.) {
        return Some(45. + (y * 2.9).cos() * 12. + (1. - x.abs() / 5.) * 24.);
    }
    if capsule(x, y + 43., 6.4, 8.) {
        return Some(193.);
    }
    if capsule(x, y + 43., 8., 9.) {
        return Some(13.);
    }
    if capsule(x, y + 12., 4.7, 3.8) {
        return Some(68. - x * 5.);
    }
    if capsule(x, y + 12., 6.2, 4.2) {
        return Some(15.);
    }
    if y < 1. && x.abs() < 1.2 || (y + 2. + 9. * a.abs().powi(3)).abs() < 0.8 {
        return Some(15.);
    }
    if art::mark((x - 5.) * 1.65 + 15., (y - 37.) * 1.65 + 14.) {
        return Some(203. - x * 2.);
    }
    let mut l = 43. + 41. * (1. - shell).sqrt() - 19. * a - 13. * t;
    if a.abs() > 0.86 && y < 32. {
        l -= 22.
    }
    if shell > 0.945 {
        l += 47.
    }
    Some(l)
}

pub fn wired_texture(ctx: &Context) -> TextureHandle {
    rasterize(ctx, "G403 HERO", wired)
}

pub fn texture(ctx: &Context, is_mouse: bool) -> TextureHandle {
    if is_mouse {
        rasterize(ctx, "mouse", mouse)
    } else {
        rasterize(ctx, "headset", headset)
    }
}

fn rasterize(ctx: &Context, name: &str, sample: fn(f32, f32) -> Option<f32>) -> TextureHandle {
    let mut pixels = Vec::with_capacity(400 * 400);
    for j in 0..400 {
        for i in 0..400 {
            let mut lum = 0.;
            let mut hits = 0;
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.75)] {
                let x = (i as f32 + dx) * 0.5 - 100.;
                let y = (j as f32 + dy) * 0.5 - 100.;
                if let Some(value) = sample(x, y) {
                    lum += value;
                    hits += 1;
                }
            }
            if hits == 0 {
                pixels.push(Color32::TRANSPARENT)
            } else {
                let grain = ((i * 389 + j * 701 + i * j * 117) % 17) as f32 * 0.48 - 4.;
                let v = (lum / hits as f32 + grain) as u8;
                pixels.push(Color32::from_rgba_unmultiplied(
                    v,
                    v,
                    v.saturating_add(1),
                    if hits == 1 { 128 } else { 255 },
                ));
            }
        }
    }
    ctx.load_texture(
        name,
        ColorImage::new([400, 400], pixels),
        TextureOptions::LINEAR,
    )
}

pub fn draw(p: &Painter, c: Pos2, image: &TextureHandle, online: bool) {
    for x in -12i32..=12 {
        for y in -6i32..=6 {
            let pos = c + vec2(x as f32 * 13., y as f32 * 13.);
            let weight = (1. - (x as f32 / 13.).powi(2) - (y as f32 / 8.).powi(2)).max(0.);
            p.circle_filled(pos, 0.95, BG.lerp_to_gamma(MUTED, weight * 0.47));
        }
    }
    for dx in [-110., 110.] {
        for dy in [-65., 65.] {
            let at = c + vec2(dx, dy);
            p.line_segment(
                [at - vec2(4., 0.), at + vec2(4., 0.)],
                Stroke::new(1_f32, RAIL),
            );
            p.line_segment(
                [at - vec2(0., 4.), at + vec2(0., 4.)],
                Stroke::new(1_f32, RAIL),
            );
        }
    }
    p.image(
        image.id(),
        Rect::from_center_size(c, vec2(200., 200.)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        if online {
            Color32::WHITE
        } else {
            Color32::from_gray(135)
        },
    );
}
