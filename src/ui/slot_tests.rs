use super::*;
use crate::{
    lighting::{Change, Paint},
    profiles::{Library, Model, Setting, Slot},
};
use std::sync::mpsc::{channel, Receiver};

fn setup() -> (Hub, Receiver<Task>) {
    let mut hub = fixture();
    // In-memory channel and library. Prevent recovery from touching the real account.
    let (tx, rx) = channel();
    hub.worker.tx = tx;
    hub.recovery_error = Some("test".into());
    hub.quick.slots = Library::memory(&[]);
    (hub, rx)
}
fn click(ctx: &Context, hub: &mut Hub, x: f32, y: f32) {
    let pos = pos2(x, y);
    for pressed in [true, false] {
        let events = vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ];
        let _ = frame(ctx, hub, vec2(1040., 720.), 1., events);
    }
}
fn draw(hub: &mut Hub) -> Context {
    let ctx = Context::default();
    style(&ctx);
    for _ in 0..3 {
        let _ = frame(&ctx, hub, vec2(1040., 720.), 1., vec![]);
    }
    ctx
}
#[test]
fn five_numbered_mouse_buttons_save_then_send_one_request_each() {
    let (mut hub, rx) = setup();
    let ctx = draw(&mut hub);
    let at = |i: usize| 360. + 41. * i as f32;
    hub.draft.hardware.eq = Some([0; 5]);
    for i in 0..5 {
        let dpi = 400 * (i as u16 + 1);
        let s = hub.draft.mouse.as_mut().unwrap();
        s.x = dpi;
        s.y = dpi;
        click(&ctx, &mut hub, at(i), 145.);
        assert!(rx.try_recv().is_err());
        assert_eq!(
            hub.quick.slots.slot(Model::Superlight, i).unwrap().setting,
            Setting::Mouse(hub.draft.mouse.unwrap())
        );
    }
    for i in 0..5 {
        click(&ctx, &mut hub, at(i), 145.);
        let task = rx.try_recv().unwrap();
        let Task::Mouse(s, _) = task else {
            panic!("mouse page queued another device")
        };
        assert_eq!(s.x, 400 * (i as u16 + 1));
        assert_eq!(s.x, s.y);
        assert!(rx.try_recv().is_err());
        let mut live = hub.live.clone().unwrap();
        live.mouse.as_mut().unwrap().settings = s;
        hub.accept(Update {
            task,
            live,
            prefs: Default::default(),
            result: Ok(()),
        });
        assert!(hub.pending.is_none());
        assert_eq!(hub.draft.hardware.eq, Some([0; 5]));
    }
    click(&ctx, &mut hub, 572., 145.);
    assert!(hub.quick.editor.is_some());
    assert!(rx.try_recv().is_err())
}
#[test]
fn keyboard_click_preserves_mouse_draft_and_targets_selected_keyboard_only() {
    let (mut hub, rx) = setup();
    let mut live = hub.live.clone().unwrap();
    live.devices
        .as_mut()
        .unwrap()
        .push(discovery::keyboard(false));
    scan(&mut hub, live);
    let ctx = draw(&mut hub);
    hub.draft.mouse.as_mut().unwrap().hz = 2000;
    click(&ctx, &mut hub, 81., 298.);
    assert_eq!(
        hub.model(),
        Some(Model::keyboard(crate::lighting::sample(false).target))
    );
    let _ = frame(&ctx, &mut hub, vec2(1040., 720.), 1., vec![]);
    click(&ctx, &mut hub, 669., 362.);
    click(&ctx, &mut hub, 524., 145.);
    assert!(rx.try_recv().is_err());
    let saved = hub
        .quick
        .slots
        .slot(Model::keyboard(crate::lighting::sample(false).target), 4)
        .unwrap()
        .setting;
    assert!(matches!(
        saved,
        Setting::Lighting(Paint {
            rgb: [156, 102, 255],
            ..
        })
    ));
    click(&ctx, &mut hub, 296., 362.);
    click(&ctx, &mut hub, 524., 145.);
    let task = rx.try_recv().unwrap();
    let Task::Light(Change::Set(t, v)) = task else {
        panic!("wrong command")
    };
    assert_eq!(saved, Setting::Lighting(v));
    assert_eq!(t.model, 0xc33f);
    assert_eq!(hub.draft.mouse.unwrap().hz, 2000);
    assert!(rx.try_recv().is_err());
    hub.accept(Update {
        live: hub.live.clone().unwrap(),
        task,
        result: Err("rejected".into()),
        prefs: Default::default(),
    });
    assert!(hub.warning && hub.lights.dirty(crate::lighting::sample(false)));
    assert!(hub.quick.requested.is_none());
    assert_eq!(hub.draft.mouse.unwrap().hz, 2000)
}
#[test]
fn profiles_never_select_a_different_device_or_touch_audio_levels() {
    let (mut hub, rx) = setup();
    let live = hub.live.clone().unwrap();
    let light = crate::lighting::sample(false);
    assert!(Model::Keyboard(0xc336, 42)
        .command(Setting::Lighting(Paint::default()), &live, Some(light))
        .is_err());
    assert!(Model::Superlight
        .command(Setting::Lighting(Paint::default()), &live, Some(light))
        .is_err());
    let mut mouse = live.values().mouse.unwrap();
    mouse.hz = 2500;
    assert!(Model::Superlight
        .command(Setting::Mouse(mouse), &live, None)
        .is_err());
    hub.page = Page::Headset;
    hub.draft.audio.output.as_mut().unwrap().muted = true;
    hub.draft.hardware.eq = Some([1, 2, 3, 4, 5]);
    hub.press_slot(2);
    hub.draft.hardware.eq = Some([0; 5]);
    hub.press_slot(2);
    let task = rx.try_recv().unwrap();
    let Task::Preset(settings, _) = task else {
        panic!("wrong command")
    };
    assert_eq!(settings.eq, Some([1, 2, 3, 4, 5]));

    let mut live = live;
    live.headset.as_mut().unwrap().settings = settings;
    hub.accept(Update {
        live,
        task,
        result: Ok(()),
        prefs: Default::default(),
    });
    assert!(hub.draft.audio.output.unwrap().muted);
    assert_eq!(hub.draft.hardware.eq, Some([1, 2, 3, 4, 5]))
}
#[test]
fn g403_profile_cannot_use_unavailable_rate() {
    let (mut hub, rx) = setup();
    scan(&mut hub, hero_live());
    let value = crate::hero::Values {
        dpi: 800,
        hz: Some(4000),
    };
    hub.quick
        .slots
        .set(
            Model::G403,
            1,
            Some(Slot {
                name: String::new(),
                setting: Setting::Hero(value),
            }),
        )
        .unwrap();
    hub.press_slot(1);
    assert!(hub.warning && rx.try_recv().is_err());
    hub.hero_draft.as_mut().unwrap().dpi = 1600;
    hub.press_slot(0);
    hub.hero_draft.as_mut().unwrap().dpi = 400;
    hub.press_slot(0);
    let Task::Hero(crate::hero::Change::Apply { before, want }, _) = rx.try_recv().unwrap() else {
        panic!("wrong command")
    };
    assert_eq!((before.dpi, want.dpi), (800, 1600));
    assert!(rx.try_recv().is_err())
}

#[test]
fn refresh_does_not_restore_and_unedited_fields_follow_live_mouse() {
    let (mut hub, rx) = setup();
    hub.refresh();
    assert!(matches!(rx.try_recv(), Ok(Task::Read)));
    let mut live = hub.live.clone().unwrap();
    hub.draft.mouse.as_mut().unwrap().x = 1600;
    let mut blank = live.clone();
    blank.mouse = Err("offline".into());
    scan(&mut hub, blank);
    live.mouse.as_mut().unwrap().settings.hz = 2000;
    scan(&mut hub, live.clone());
    let v = hub.draft.mouse.unwrap();
    assert_eq!((v.x, v.hz), (1600, 2000));
    live.mouse.as_mut().unwrap().target = crate::hidpp::Binding::sample(crate::mouse::WIRED);
    scan(&mut hub, live.clone());
    assert_eq!(hub.draft.mouse, live.values().mouse);
    assert!(rx.try_recv().is_err());
}
#[test]
fn keyboard_draft_survives_temporary_disconnect_and_g403_reloads_only_edited_fields() {
    let (mut hub, rx) = setup();
    let blank = hub.live.clone().unwrap();
    let status = crate::lighting::sample(false);
    let color = Paint {
        brightness: 13,
        ..Paint::default()
    };
    hub.lights.edit(status, color);
    scan(&mut hub, blank.clone());
    let mut live = hero_live();
    live.devices
        .as_mut()
        .unwrap()
        .push(discovery::keyboard(false));
    scan(&mut hub, live.clone());
    assert_eq!(hub.lights.value(status), color);
    hub.hero_draft.as_mut().unwrap().dpi = 1600;
    scan(&mut hub, blank);
    scan(&mut hub, live);
    assert_eq!(hub.hero_draft.unwrap().dpi, 1600);
    assert!(rx.try_recv().is_err());
}
#[test]
fn audio_only_receiver_has_one_page_and_preserves_review_access() {
    let (mut hub, _) = setup();
    let mut live = hub.live.clone().unwrap();
    live.headset = Err("offline".into());
    let receiver = live
        .devices
        .as_mut()
        .unwrap()
        .iter_mut()
        .find(|d| d.pid == headset::RECEIVER)
        .unwrap();
    receiver.peers.clear();
    assert!(live.has_headset());
    assert!(!live.extras().iter().any(|e| e.key.pid == headset::RECEIVER));
    scan(&mut hub, live);
    hub.page = Page::Headset;
    assert_eq!(hub.model(), Some(Model::ProX2));
}

#[test]
fn active_profile_must_match_fresh_reads_even_when_the_ui_is_stale() {
    let (hub, _) = setup();
    let mut live = hub.live.unwrap();
    let settings = live.values().hardware;
    let preset = Model::ProX2
        .command(Setting::Sound(settings), &live, None)
        .unwrap();
    assert!(preset.verify(&live).is_ok());
    live.headset.as_mut().unwrap().settings.eq = Some([0; 5]);
    assert!(preset.verify(&live).is_err());
    let current = live.mouse.as_ref().unwrap();
    let task = Task::Mouse(current.settings, current.target);
    assert!(task.verify(&live).is_ok());
    live.mouse.as_mut().unwrap().settings.hz = 125;
    assert!(task.verify(&live).is_err());
    assert!(task.verify(&disconnected(None)).is_err())
}

#[test]
fn offline_settings_can_disable_a_reconnect_without_applying_anything() {
    let (mut hub, rx) = setup();
    scan(&mut hub, disconnected(None));
    hub.page = Page::Settings;
    hub.prefs.radio_hz = Some(4000);
    hub.prefs.eq = Some([2; 5]);
    let ctx = draw(&mut hub);
    click(&ctx, &mut hub, 924., 610.);
    let Task::Remember(p) = rx.try_recv().unwrap() else {
        panic!("unexpected command")
    };
    assert_eq!(p.radio_hz, Some(4000));
    assert_eq!(p.eq, None);
    assert!(rx.try_recv().is_err());
}

#[test]
fn inventory_opens_an_actual_device_without_sending_any_commands() {
    let (mut hub, rx) = setup();
    hub.page = Page::Devices;
    let ctx = draw(&mut hub);
    click(&ctx, &mut hub, 554., 201.);
    assert!(hub.page == Page::Headset);
    assert!(rx.try_recv().is_err());
}

#[test]
fn matching_waking_mouse_is_promoted_once_after_a_missed_read() {
    let mut live = fixture().live.unwrap();
    let mut m = live.mouse.unwrap();
    m.target = crate::hidpp::Binding::new(mouse::RADIO, 1, None, [1; 4]);
    let list = live.devices.as_mut().unwrap();
    let receiver = list.iter_mut().find(|d| d.pid == mouse::RADIO).unwrap();
    let peer = &mut receiver.peers[0];
    peer.native = false;
    peer.kind = discovery::Kind::Mouse;
    peer.name = "PRO X 2".into();
    let mut other = m.clone();
    other.address = 2;
    assert!(discovery::retry_mouse(list, || Ok(other)).is_none());
    assert!(discovery::retry_mouse(list, || Ok(m)).is_some());
    assert!(discovery::extras(list).is_empty());
    assert!(discovery::retry_mouse(list, || panic!()).is_none());
}

#[test]
fn old_profiles_remain_visible_in_a_compact_window() {
    let (mut hub, _) = setup();
    hub.recovery_error = None;
    hub.quick.manage(Model::Superlight, 0);
    let ctx = Context::default();
    style(&ctx);
    let mut visible = false;
    for _ in 0..4 {
        visible = frame(&ctx, &mut hub, vec2(880., 708.), 1., vec![])
            .shapes
            .iter()
            .any(|s| {
                if let Shape::Text(t) = &s.shape {
                    t.galley.text() == tr("Старые профили", "Legacy profiles")
                        && s.clip_rect.contains(t.pos)
                } else {
                    false
                }
            });
    }
    assert!(visible);
}
