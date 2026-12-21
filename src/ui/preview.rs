//! Exercise the real renderer with a deterministic fixture. No Windows
//! devices, profiles or startup settings are read or changed here.
use super::*;
use crate::{audio, discovery, headset, mouse};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

fn fixture() -> Hub {
    let live = Live {
        devices: Ok([0x0af7, 0xc232, 0xc54d]
            .into_iter()
            .map(discovery::sample)
            .collect()),
        audio: audio::Audio {
            mic: Some(audio::Level {
                percent: 78,
                muted: false,
            }),
            output: Some(audio::Level {
                percent: 56,
                muted: false,
            }),
        },
        mouse: Ok(mouse::Mouse {
            address: 1,
            battery: Some(Battery {
                pct: 87,
                charging: false,
            }),
            usb: false,
            onboard: false,
            settings: mouse::Settings {
                x: 800,
                y: 800,
                hz: 4000,
                lift: 2,
            },
            steps: (100..=44000).step_by(10).collect(),
            mask: 127,
        }),
        headset: Ok(headset::Headset {
            battery: Battery {
                pct: 68,
                charging: false,
            },
            settings: headset::Settings {
                sleep: Some(15),
                tone: Some(22),
                noise: Some(true),
                eq: Some([6, 4, 1, 6, 8]),
            },
        }),
    };
    let mut app = Hub {
        worker: Worker::dummy(),
        tray: Some(Tray::default()),
        draft: live.values(),
        live: Some(live),
        prefs: Default::default(),
        recovery: Default::default(),
        disconnected: Default::default(),
        recovery_error: None,
        pending: None,
        split: false,
        eq: false,
        page: Page::Mouse,
        options: Default::default(),
        options_error: None,
        login: Ok(startup::State::Off),
        images: [None, None],
        copied: false,
        profiles: vec![],
        name: String::new(),
        save_error: None,
        message: String::new(),
        warning: false,
        confirm: None,
    };

    app.prefs.radio_hz = Some(4000);
    app.prefs.eq = app.draft.hardware.eq;
    app.profiles = ["Competitive", "Music"]
        .into_iter()
        .map(|name| Profile {
            name: name.into(),
            settings: app.draft,
        })
        .collect();
    app.recovery.before = app.draft;
    app.recovery.requested = app.draft;
    app
}
fn frame(ctx: &Context, app: &mut Hub, size: Vec2, scale: f32, events: Vec<Event>) -> FullOutput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    raw.viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    ctx.run(raw, |ctx| app.update(ctx))
}
#[test]
fn edit_then_change_device_preserves_draft() {
    let ctx = Context::default();
    style(&ctx);
    let mut app = fixture();
    let click = |app: &mut Hub, x: f32, y: f32| {
        let at = pos2(x, y);
        for pressed in [true, false] {
            let events = vec![
                Event::PointerMoved(at),
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ];
            let _ = frame(&ctx, app, vec2(1040., 720.), 1., events);
        }
    };
    for _ in 0..3 {
        let _ = frame(&ctx, &mut app, vec2(1040., 720.), 1., vec![]);
    }
    click(&mut app, 779., 307.);
    assert_eq!(app.draft.mouse.unwrap().x, 1600);
    click(&mut app, 945., 427.);
    assert_eq!(app.draft.mouse.unwrap().hz, 8000);
    click(&mut app, 66., 225.);
    assert!(app.page == Page::Headset);
    click(&mut app, 825., 225.);
    assert!(app.eq);
    let _ = frame(&ctx, &mut app, vec2(1040., 720.), 1., vec![]);
    click(&mut app, 375., 478.);
    assert_eq!(app.draft.hardware.eq.unwrap()[0], -3);
    click(&mut app, 80., 166.);
    assert!(app.page == Page::Mouse);
    assert_eq!(app.draft.mouse.unwrap().x, 1600);
    click(&mut app, 740., 678.);
    assert_eq!(app.draft.mouse.unwrap().x, 800);
    assert_eq!(app.draft.hardware.eq.unwrap()[0], -3);
}
#[test]
fn no_tray_means_close_exits() {
    let mut app = fixture();
    app.tray = None;
    assert!(app.options.close_to_tray);
    assert!(!app.close_to_tray());
}
#[test]
#[ignore = "Set RHUB_PREVIEW to a directory for rendered .bgra files"]
fn gallery() {
    let dir = std::path::PathBuf::from(std::env::var_os("RHUB_PREVIEW").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = Context::default();
    style(&ctx);
    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false);
    let mut app = fixture();
    for suffix in ["en", "ru"] {
        crate::lang::preview(suffix == "en");
        for (page, screen) in [
            (Page::Mouse, "mouse"),
            (Page::Headset, "sound"),
            (Page::Headset, "eq"),
            (Page::Devices, "devices"),
            (Page::Profiles, "profiles"),
            (Page::Settings, "settings"),
            (Page::Mouse, "split"),
        ] {
            app.page = page;
            app.eq = screen == "eq";
            app.split = screen == "split";
            app.draft = app.live.as_ref().unwrap().values();
            app.message = tr("Данные обновлены", "Devices refreshed").into();
            if app.eq {
                app.draft.hardware.eq = Some([4, 2, -1, 3, 6]);
                app.message.clear();
            }
            if app.split {
                app.draft.mouse.as_mut().unwrap().y = 1200;
                app.message.clear();
            }
            for (w, h, scale) in [(1040, 720, 1.5), (880, 708, 1.)] {
                let (pxw, pxh) = ((w as f32 * scale) as usize, (h as f32 * scale) as usize);
                let mut px = vec![0u8; pxw * pxh * 4];
                for _ in 0..3 {
                    let out = frame(&ctx, &mut app, vec2(w as f32, h as f32), scale, vec![]);
                    let shapes = ctx.tessellate(out.shapes, scale);
                    let mut dst = BufferMutRef::new(bytemuck::cast_slice_mut(&mut px), pxw, pxh);
                    renderer.render(&mut dst, &shapes, &out.textures_delta, scale);
                }
                std::fs::write(dir.join(format!("{screen}-{suffix}-{pxw}.bgra")), px).unwrap();
            }
        }
    }
}
