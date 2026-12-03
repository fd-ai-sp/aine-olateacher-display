use classroom_link::Pairings;

#[test]
fn a_code_is_consumed_once_and_only_the_confirmed_pc_can_send() {
    let mut p = Pairings::default();
    let code = p.issue_code();
    assert!(p.request("其他电脑", "wrong").is_err());
    let waiting = p.request("教室一", &code).unwrap();
    assert!(p.request("教室二", &code).is_err());
    assert!(waiting.try_recv().is_err());
    let first = p.pending().remove(0);
    assert_eq!(first.name, "教室一");
    p.decide_request(&first.id, true);
    let grant = waiting.recv().unwrap().unwrap();
    assert_eq!(p.sender(&grant.token).unwrap().1, "教室一");
    assert!(p.sender("unpaired").is_none());
    let code = p.issue_code();
    let denied = p.request("教室二", &code).unwrap();
    p.decide_request(&p.pending()[0].id, false);
    assert!(denied.recv().unwrap().is_none());
}

#[test]
fn one_screen_invite_can_pair_two_pcs_without_overwriting_either_decision() {
    let mut p = Pairings::default();
    let invite = p.invite();
    let a = p
        .request_invite("备课电脑", "陈老师", None, &invite)
        .unwrap();
    let b = p
        .request_invite("备课电脑", "李老师", None, &invite)
        .unwrap();
    let pending = p.pending();
    assert_eq!(pending.len(), 2);
    assert!(p.decide_request(&pending[1].id, false));
    assert!(b.recv().unwrap().is_none());
    assert!(a.try_recv().is_err());
    assert!(!p.decide_request(&pending[1].id, true));
    assert!(p.decide_request(&pending[0].id, true));
    let grant = a.recv().unwrap().unwrap();
    assert_eq!(p.sender(&grant.token).unwrap().1, "陈老师 · 备课电脑");
    assert_eq!(p.online().len(), 1);
    assert!(p.request_invite("其他电脑", "", None, "unknown").is_err());
}

#[test]
fn re_pairing_with_a_private_device_proof_recovers_only_that_source() {
    let mut p = Pairings::default();
    let invite = p.invite();
    let keys = ["a".repeat(64), "b".repeat(64)];
    let mut ids = vec![];
    for key in [&keys[0], &keys[1], &keys[0]] {
        let rx = p.request_invite("教师电脑", "陈老师", Some(key), &invite).unwrap();
        let request = p.pending().remove(0);
        assert!(p.decide_request(&request.id, true));
        let grant = rx.recv().unwrap().unwrap();
        let source = p.sender(&grant.token).unwrap().0;
        assert_ne!(source, *key);
        ids.push(source);
        p.disconnect(&grant.token);
        assert!(p.online().is_empty());
        assert!(p.sender(&grant.token).is_none());
    }
    assert_ne!(ids[0],ids[1]);
    assert_eq!(ids[0],ids[2]);
}
