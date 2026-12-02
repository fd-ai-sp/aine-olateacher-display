use classroom_link::Pairings;

#[test]
fn a_code_is_consumed_once_and_only_the_confirmed_pc_can_send() {
    let mut p = Pairings::default();
    let code = p.issue_code();
    assert!(p.request("其他电脑", "wrong").is_err());
    let waiting = p.request("教室一", &code).unwrap();
    assert!(p.request("教室二", &code).is_err());
    assert!(waiting.try_recv().is_err());
    assert_eq!(p.pending_name(), Some("教室一"));
    p.decide(true);
    let grant = waiting.recv().unwrap().unwrap();
    assert_eq!(p.sender(&grant.token).unwrap().1, "教室一");
    assert!(p.sender("unpaired").is_none());
    let code = p.issue_code();
    let denied = p.request("教室二", &code).unwrap();
    p.decide(false);
    assert!(denied.recv().unwrap().is_none());
}
