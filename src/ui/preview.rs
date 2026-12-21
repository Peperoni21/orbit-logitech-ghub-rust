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
            target: crate::hidpp::Binding::sample(mouse::RADIO),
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
            target: crate::hidpp::Binding::sample(headset::RECEIVER),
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
        hero_draft: None,
        live: Some(live),
        prefs: Default::default(),
        recovery: Default::default(),
        disconnected: Default::default(),
        held_mouse: None,
        held_hero: None,
        headset_binding: None,
        recovery_error: None,
        pending: None,
        split: false,
        eq: false,
        page: Page::Mouse,
        options: Default::default(),
        options_error: None,
        login: Ok(startup::State::Off),
        images: [None, None, None],
        copied: false,
        quick: library::Quick::new(crate::profiles::Library::memory(&[]), vec![]),
        lights: Default::default(),
        legacy_error: None,
        message: String::new(),
        warning: false,
    };

    app.prefs.radio_hz = Some(4000);
    app.prefs.eq = app.draft.hardware.eq;
    let legacy: Vec<Profile> = ["Competitive", "Music"]
        .into_iter()
        .map(|name| Profile {
            name: name.into(),
            settings: app.draft,
        })
        .collect();
    app.quick = library::Quick::new(crate::profiles::Library::memory(&legacy), legacy);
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
    for suffix in ["en", "ru"] {
        crate::lang::preview(suffix == "en");
        for (page, screen) in [
            (Page::Mouse, "mouse"),
            (Page::Headset, "sound"),
            (Page::Headset, "eq"),
            (Page::Devices, "devices"),
            (Page::Mouse, "profiles"),
            (Page::Devices, "keyboard"),
            (Page::Devices, "mono"),
            (Page::Devices, "other"),
            (Page::Devices, "many"),
            (Page::Settings, "settings"),
            (Page::Mouse, "split"),
            (Page::Hero, "g403"),
            (Page::Hero, "detected"),
            (Page::Devices, "empty"),
        ] {
            let mut app = fixture();
            match screen {
                "keyboard" | "mono" | "other" | "many" => {
                    let mut live = fixture().live.unwrap();
                    let list = live.devices.as_mut().unwrap();
                    if screen == "other" {
                        list.push(discovery::sample(0xc092))
                    } else {
                        list.push(discovery::keyboard(screen == "mono"))
                    }
                    if screen == "many" {
                        list.extend(
                            [0xc333, 0xc342, 0xc092, 0xc539, 0xface, 0xc08f]
                                .into_iter()
                                .map(discovery::sample),
                        )
                    }
                    scan(&mut app, live)
                }
                "g403" => scan(&mut app, hero_live()),
                "detected" => scan(&mut app, disconnected(Some(crate::hero::PID))),
                "empty" => scan(&mut app, disconnected(None)),
                _ => {}
            }
            app.page = if matches!(screen, "keyboard" | "mono" | "other" | "many") {
                let live = app.live.as_ref().unwrap();
                Page::Extra(discovery::extras(live.devices.as_ref().unwrap())[0].key)
            } else {
                page
            };
            if screen == "profiles" {
                app.quick.manage(crate::profiles::Model::Superlight, 0)
            }
            if screen == "keyboard" {
                use crate::profiles::{Model, Setting, Slot};
                for (i, rgb) in [[255, 110, 60], [76, 218, 250], [58, 222, 159]]
                    .into_iter()
                    .enumerate()
                {
                    app.quick
                        .slots
                        .set(
                            Model::keyboard(crate::lighting::sample(false).target),
                            i,
                            Some(Slot {
                                name: String::new(),
                                setting: Setting::Lighting(crate::lighting::Paint {
                                    rgb,
                                    brightness: 75,
                                }),
                            }),
                        )
                        .unwrap()
                }
            }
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
            for (w, h, scale) in [
                (1040, 720, 1.5),
                (880, 708, 1.),
                (900, 520, 1.),
                (1440, 906, 1.),
            ] {
                if matches!(w, 900 | 1440) && screen != "mouse" {
                    continue;
                }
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

fn disconnected(pid: Option<u16>) -> Live {
    let devices = pid
        .into_iter()
        .map(|pid| {
            let mut d = discovery::sample(pid);
            d.managed = false;
            d.peers.clear();
            d
        })
        .collect();
    Live {
        devices: Ok(devices),
        mouse: Err("offline".into()),
        headset: Err("offline".into()),
        audio: Default::default(),
    }
}
fn scan(app: &mut Hub, live: Live) {
    app.accept(Update {
        live,
        task: Task::Scan,
        result: Ok(()),
        prefs: Default::default(),
    })
}
fn rendered(app: &mut Hub) -> String {
    let ctx = Context::default();
    style(&ctx);
    let mut text = String::new();
    for _ in 0..3 {
        text.clear();
        for shape in frame(&ctx, app, vec2(1040., 720.), 1., vec![]).shapes {
            if let Shape::Text(t) = shape.shape {
                text.push_str(t.galley.text());
                text.push('\n');
            }
        }
    }
    text
}
#[test]
fn discovery_empty_has_no_demo_devices() {
    let mut app = fixture();
    scan(&mut app, disconnected(None));
    let text = rendered(&mut app);
    assert!(
        !text.contains("SUPERLIGHT") && !text.contains("PRO X 2"),
        "unexpected device on empty PC: {text}"
    );
}
#[test]
fn discovery_g403_is_the_only_mouse() {
    let mut app = fixture();
    app.live = None;
    app.page = Page::Devices;
    app.draft = Draft::default();
    scan(&mut app, disconnected(Some(0xc08f)));
    let text = rendered(&mut app);
    assert!(
        text.contains("G403 HERO") && !text.contains("SUPERLIGHT") && !text.contains("PRO X 2"),
        "wrong hardware: {text}"
    );
}

fn hero_live() -> Live {
    let mut live = disconnected(Some(crate::hero::PID));
    let device = &mut live.devices.as_mut().unwrap()[0];
    device.managed = true;
    device.hero = Some(Ok(crate::hero::State {
        target: crate::hidpp::Binding::sample(crate::hero::PID),
        current: crate::hero::Values {
            dpi: 800,
            hz: Some(1000),
        },
        rates: vec![125, 250, 500, 1000],
        steps: (100..=25600).step_by(50).collect(),
        onboard: true,
    }));
    live
}
#[test]
fn discovery_startup_and_unplug_never_show_unrelated_devices() {
    let mut app = fixture();
    app.live = None;
    app.page = Page::Devices;
    app.pending = Some(Task::Scan);
    app.draft = Draft::default();
    let blank = rendered(&mut app);
    assert!(!blank.contains("SUPERLIGHT") && !blank.contains("PRO X 2") && !blank.contains("G403"));
    let live = hero_live();
    let report = discovery::report(live.devices.as_ref().unwrap());
    assert!(
        report.contains("g403=dpi+rate") && !report.contains("800 DPI") && !report.contains("1000")
    );
    assert!(live.tip().contains("G403 HERO") && !live.tip().contains("PRO X"));
    scan(&mut app, live);
    assert!(app.page == Page::Hero);
    let view = rendered(&mut app);
    assert!(
        view.contains("G403 HERO") && view.contains("800 DPI") && view.contains("125"),
        "{view}"
    );
    assert!(!view.contains("SUPERLIGHT") && !view.contains("PRO X 2") && !view.contains("8000"));
    app.hero_draft.as_mut().unwrap().dpi = 1600;
    let mut changed = hero_live();
    changed.devices.as_mut().unwrap()[0]
        .hero
        .as_mut()
        .unwrap()
        .as_mut()
        .unwrap()
        .current
        .hz = Some(500);
    scan(&mut app, changed);
    assert_eq!(
        app.hero_draft,
        Some(crate::hero::Values {
            dpi: 1600,
            hz: Some(500)
        })
    );
    scan(&mut app, disconnected(None));
    assert!(app.page == Page::Devices && app.hero_draft.is_none());
    assert!(!rendered(&mut app).contains("G403"));
}
#[test]
fn discovery_only_connected_pro_x_device_has_navigation() {
    let mut app = fixture();
    let mut hs = fixture().live.unwrap();
    hs.mouse = Err("offline".to_owned());
    scan(&mut app, hs);
    assert!(app.page == Page::Headset);
    let view = rendered(&mut app);
    assert!(view.contains("PRO X 2") && !view.contains("SUPERLIGHT"));
    let mut mouse = fixture().live.unwrap();
    mouse.headset = Err("offline".to_owned());
    mouse.devices = Ok(vec![discovery::sample(0xc54d)]);
    scan(&mut app, mouse);
    assert!(app.page == Page::Mouse);
    let view = rendered(&mut app);
    assert!(!view.contains("PRO X 2") && view.contains("SUPERLIGHT"));
    app.page = Page::Settings;
    scan(&mut app, disconnected(None));
    assert!(app.page == Page::Settings);
}

#[cfg(test)]
#[path = "slot_tests.rs"]
mod slot_tests;
