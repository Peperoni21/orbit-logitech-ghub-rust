use super::*;

struct Keyboard {
    pid: u16,
    owner: u8,
    host: bool,
    kind: u8,
    writes: Vec<(u8, u8, Vec<u8>)>,
    color: [u8; 3],
    reject: bool,
    static_effect: bool,
    break_release: bool,
    missing_global: bool,
    bad_echo: bool,
    mono: bool,
    read_error: bool,
}
impl Keyboard {
    fn new(pid: u16) -> Self {
        Self {
            pid,
            owner: 0,
            host: false,
            kind: 0,
            writes: vec![],
            color: [0; 3],
            reject: false,
            static_effect: true,
            break_release: false,
            missing_global: false,
            bad_echo: false,
            mono: false,
            read_error: false,
        }
    }
    fn inspect(&mut self) -> Res<Endpoint> {
        inspect(
            self,
            self.pid,
            255,
            Some(windows::core::GUID::from_u128(42)),
        )
    }
}
impl Transport for Keyboard {
    fn call(&mut self, f: u8, func: u8, data: &[u8]) -> Res<[u8; 16]> {
        let mut r = [0; 16];
        match (f, func, data) {
            (0, 0, [0, 3]) => r[0] = 2,
            (0, 0, [0, 5]) => r[0] = 4,
            (0, 0, [0x80, 0x70 | 0x71]) => r[0] = 10,
            (0, 0, [0x81, 1]) => r[0] = 11,
            (2, 0, []) => {
                r[6] = 8;
                r[7..9].copy_from_slice(&self.pid.to_be_bytes())
            }
            (4, 2, []) => r[0] = self.kind,
            (10, 0, [255, 255, 0]) => {
                r[..3].copy_from_slice(&[255, 0, 2]);
                if self.mono {
                    r[6] = 8
                }
            }
            (10, 0, [zone, 255, 0]) => r[..5].copy_from_slice(&[*zone, 0, 0, 2 - zone, 4]),
            (10, 0, [zone, idx, 0]) | (10, 2, [zone, idx]) => r[..4].copy_from_slice(&[
                *zone,
                if self.bad_echo { 255 } else { *idx },
                0,
                u8::from(*idx == 2 && self.static_effect),
            ]),
            (10, 0, []) => {
                r[..5].copy_from_slice(&[6, 0, 1, 0, if self.pid == 0xc33a { 8 } else { 0 }])
            }
            (10, 1, [zone]) => r[..4].copy_from_slice(&[
                *zone,
                0,
                if self.missing_global && *zone == 0 {
                    2
                } else {
                    1
                },
                5,
            ]),
            (10, 12, [0]) if self.read_error => return Err("unavailable".into()),
            (10, 12, [0]) => r[1..4].copy_from_slice(&self.color),
            (10, 5, [0]) => r[1] = self.owner,
            (11, 6, [0]) => r[0] = u8::from(!self.host),
            _ => {
                self.writes.push((f, func, data.to_vec()));
                match (f, func, data) {
                    (10, 5, [1, flag, _]) => self.owner = *flag,
                    (11, 6, [3]) if self.break_release => return Err("host".into()),
                    (11, 6, [mode @ (3 | 5)]) => self.host = *mode == 5,
                    (10, 1 | 3, bytes) if bytes.len() == 13 => {
                        if self.reject {
                            return Err("rejected".into());
                        }
                        self.color.copy_from_slice(&bytes[2..5])
                    }
                    _ => panic!("Unexpected command {f}/{func} {data:?}"),
                }
            }
        }
        Ok(r)
    }
}
const ORANGE: Paint = Paint {
    rgb: [255, 110, 60],
    brightness: 50,
};
#[test]
fn profiles_claim_only_on_explicit_set_and_release_on_request() {
    let mut kb = Keyboard::new(0xc358);
    let mut session = Session::default();
    let endpoint = kb.inspect().unwrap();
    let target = endpoint.status.target;
    assert!(kb.writes.is_empty());
    session
        .send(&mut kb, endpoint, Change::Set(target, ORANGE))
        .unwrap();
    assert_eq!(
        kb.writes,
        [
            (11, 6, vec![5]),
            (10, 5, vec![1, 3, 4]),
            (10, 1, vec![1, 2, 128, 55, 30, 2, 0, 0, 0, 0, 0, 0, 1])
        ]
    );
    let mut current = kb.inspect().unwrap();
    session.reconcile(&mut current.status);
    assert_eq!(current.status.last, Some(ORANGE));
    session
        .send(&mut kb, current, Change::Release(target))
        .unwrap();
    assert_eq!(&kb.writes[3..], &[(10, 5, vec![1, 0, 0]), (11, 6, vec![3])]);
    assert!(!kb.host && kb.owner == 0);
}
#[test]
fn zones_uses_ram_zero_and_readback() {
    let mut kb = Keyboard::new(0xc336);
    let endpoint = kb.inspect().unwrap();
    let t = endpoint.status.target;
    assert_eq!(t.zone, 0);
    Session::default()
        .send(&mut kb, endpoint, Change::Set(t, ORANGE))
        .unwrap();
    assert_eq!(
        kb.writes,
        [(10, 3, vec![0, 2, 128, 55, 30, 0, 0, 0, 0, 0, 0, 0, 0])]
    );
    let mut kb = Keyboard::new(0xc33a);
    let t = kb.inspect().unwrap().status.target;
    assert!(t.mono && !t.accepts(ORANGE));
}
#[test]
fn release_after_rejected_set_and_leave_other_hosts_alone() {
    let mut kb = Keyboard::new(0xc355);
    let mut session = Session::default();
    kb.owner = 3;
    let endpoint = kb.inspect().unwrap();
    let t = endpoint.status.target;
    assert!(session
        .send(&mut kb, endpoint, Change::Set(t, ORANGE))
        .is_err());
    assert!(kb.writes.is_empty());
    kb.owner = 0;
    kb.reject = true;
    let endpoint = kb.inspect().unwrap();
    assert!(session
        .send(&mut kb, endpoint, Change::Set(t, ORANGE))
        .is_err());
    assert!(!kb.host && kb.owner == 0 && session.empty());
}
#[test]
fn legacy_rgb_never_changes_onboard_mode() {
    let mut kb = Keyboard::new(0xc33f);
    let endpoint = kb.inspect().unwrap();
    let t = endpoint.status.target;
    Session::default()
        .send(&mut kb, endpoint, Change::Set(t, ORANGE))
        .unwrap();
    assert_eq!(kb.writes.len(), 2);
    assert!(kb.writes.iter().all(|(f, _, _)| *f == 10));
}
#[test]
fn reject_wrong_kind_unknown_model_bad_capabilities_or_different_slot() {
    let mut kb = Keyboard::new(0xc336);
    kb.kind = 3;
    assert!(kb.inspect().is_err());
    kb.kind = 0;
    kb.static_effect = false;
    assert!(kb.inspect().is_err());
    kb.pid = 0xdead;
    assert!(kb.inspect().is_err());
    assert!(kb.writes.is_empty());
    let mut device = [0; 16];
    device[1] = 1;
    device[6] = 14;
    device[7..13].copy_from_slice(&[0xb3, 0x8a, 0x40, 0xb5, 0xc3, 0x56]);
    assert_eq!(model_id(0xc547, 2, &device), Some(0xc356));
    assert_eq!(model_id(0xc547, 255, &device), None);
    assert_eq!(model_id(0xc548, 2, &device), None);
    device[12] = 0x57;
    assert_eq!(model_id(0xc547, 2, &device), None);
    device[6] = 15;
    assert_eq!(model_id(0xc547, 2, &device), None);
}

#[test]
fn no_fallback_to_a_region_or_unverified_readback() {
    let mut kb = Keyboard::new(0xc336);
    kb.missing_global = true;
    assert!(kb.inspect().is_err());
    kb.missing_global = false;
    kb.read_error = true;
    assert!(kb.inspect().is_err());
    kb.read_error = false;
    kb.bad_echo = true;
    assert!(kb.inspect().is_err());
    kb.pid = 0xc33f;
    kb.bad_echo = false;
    kb.mono = true;
    let t = kb.inspect().unwrap().status.target;
    assert!(t.mono && !t.accepts(ORANGE));
    assert!(kb.writes.is_empty());
}
#[test]
fn retry_partial_release_only_restores_the_missing_transition() {
    let mut kb = Keyboard::new(0xc358);
    let mut s = Session::default();
    let e = kb.inspect().unwrap();
    let t = e.status.target;
    s.send(&mut kb, e, Change::Set(t, ORANGE)).unwrap();
    kb.break_release = true;
    let e = kb.inspect().unwrap();
    assert!(s.send(&mut kb, e, Change::Release(t)).is_err());
    assert!(kb.owner == 0 && kb.host);
    let mut e = kb.inspect().unwrap();
    s.reconcile(&mut e.status);
    assert!(e.status.ours && e.status.cleanup && e.status.last.is_none());
    kb.break_release = false;
    kb.writes.clear();
    s.send(&mut kb, e, Change::Release(t)).unwrap();
    assert_eq!(kb.writes, [(11, 6, vec![3])]);
    assert!(s.empty() && !kb.host);
}
#[test]
fn never_release_a_new_owner_after_a_slot_disappears_or_flags_change() {
    for disconnect in [true, false] {
        let mut kb = Keyboard::new(0xc358);
        let mut s = Session::default();
        let e = kb.inspect().unwrap();
        let t = e.status.target;
        s.send(&mut kb, e, Change::Set(t, ORANGE)).unwrap();
        if disconnect {
            assert!(s.reconcile_scan(&mut []).is_err());
        } else {
            kb.owner = 1;
        }
        kb.writes.clear();
        let mut e = kb.inspect().unwrap();
        s.reconcile(&mut e.status);
        assert!(s.empty() && !e.status.ours);
        assert!(s.send(&mut kb, e, Change::Release(t)).is_err());
        assert!(kb.writes.is_empty());
    }
}

#[test]
fn same_keyboard_model_has_independent_profiles_and_no_cross_target_commands() {
    use crate::profiles::Model;
    let mut kb = Keyboard::new(0xc358);
    let a = kb.inspect().unwrap().status.target;
    let b = inspect(
        &mut kb,
        0xc358,
        255,
        Some(windows::core::GUID::from_u128(77)),
    )
    .unwrap();
    assert_ne!(Model::keyboard(a), Model::keyboard(b.status.target));
    assert!(Session::default()
        .send(&mut kb, b, Change::Set(a, ORANGE))
        .is_err());
    assert!(kb.writes.is_empty());
}
#[test]
fn never_claim_profile_mode_that_was_already_controlled() {
    let mut kb = Keyboard::new(0xc355);
    kb.host = true;
    let e = kb.inspect().unwrap();
    assert!(e.status.controlled());
    let t = e.status.target;
    assert!(Session::default()
        .send(&mut kb, e, Change::Set(t, ORANGE))
        .is_err());
    assert!(kb.host && kb.writes.is_empty())
}
