use classroom_link::{Inbox, Manifest};
use std::io::Cursor;

#[test]
fn a_truncated_saved_file_is_withheld_and_the_same_request_can_repair_it() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    let req = inbox.create("one", "PC", &manifest()).unwrap();
    inbox
        .upload("one", &req.transfer_id, Cursor::new(b"abc"))
        .unwrap();
    let file = inbox.saved().unwrap().remove(0).path;
    drop(inbox);
    std::fs::write(file, b"a").unwrap();
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    assert!(inbox.saved().unwrap().is_empty());
    assert_eq!(
        inbox.create("one", "PC", &manifest()).unwrap().state,
        "failed"
    );
    inbox
        .upload("one", &req.transfer_id, Cursor::new(b"abc"))
        .unwrap();
    assert_eq!(inbox.saved().unwrap().len(), 1);
}

#[test]
fn bad_bytes_foreign_senders_and_conflicting_retries_do_not_publish_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    let m = manifest();
    let id = inbox.create("one", "PC", &m).unwrap().transfer_id;
    assert!(inbox.upload("other", &id, Cursor::new(b"abc")).is_err());
    assert!(inbox.status("other", &id).is_err());
    assert!(inbox.upload("one", &id, Cursor::new(b"ab")).is_err());
    assert!(inbox.upload("one", &id, Cursor::new(b"abd")).is_err());
    assert!(inbox.upload("one", &id, Cursor::new(b"abcd")).is_err());
    assert!(inbox.saved().unwrap().is_empty());
    let mut changed = m.clone();
    changed.display_name = "另一题.png".into();
    assert!(inbox.create("one", "PC", &changed).is_err());
    changed.target_device_id = "other-screen".into();
    assert!(inbox.create("two", "PC", &changed).is_err());
    inbox.upload("one", &id, Cursor::new(b"abc")).unwrap();
    let other = inbox.create("two", "PC", &m).unwrap();
    assert_ne!(other.transfer_id, id);
    inbox
        .upload("two", &other.transfer_id, Cursor::new(b"abc"))
        .unwrap();
    drop(inbox);
    let reopened = Inbox::open(dir.path(), "ops").unwrap();
    let sources: std::collections::HashSet<_> = reopened.saved().unwrap().into_iter().map(|f|f.sender_id).collect();
    assert_eq!(sources, ["one".to_owned(), "two".to_owned()].into_iter().collect());
}

#[test]
fn a_standalone_teaching_page_is_saved_with_its_format_intact() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    let mut m = manifest();
    m.content_type = "text/html".into();
    m.display_name = "图形分类课件.html".into();
    let receipt = inbox.create("teacher", "PC", &m).unwrap();
    inbox
        .upload("teacher", &receipt.transfer_id, Cursor::new(b"abc"))
        .unwrap();
    let f = inbox.saved().unwrap().pop().unwrap();
    assert_eq!(f.path.extension().unwrap(), "html");
}

fn manifest() -> Manifest {
    Manifest {
        request_id: "lesson-1".into(),
        target_device_id: "ops".into(),
        display_name: "题图.png".into(),
        content_type: "image/png".into(),
        size_bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    }
}

#[test]
fn a_receipt_means_the_complete_file_can_be_reopened_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    let pending = inbox.create("sender-1", "教师电脑", &manifest()).unwrap();
    assert_eq!(pending.state, "pending");
    assert!(inbox.saved().unwrap().is_empty());
    let receipt = inbox
        .upload("sender-1", &pending.transfer_id, Cursor::new(b"abc"))
        .unwrap();
    assert_eq!(receipt.state, "saved");
    drop(inbox);
    let inbox = Inbox::open(dir.path(), "ops").unwrap();
    let rows = inbox.saved().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sender_name, "教师电脑");
    assert_eq!(rows[0].display_name, "题图.png");
    assert_eq!(std::fs::read(&rows[0].path).unwrap(), b"abc");
    assert_eq!(
        inbox.create("sender-1", "教师电脑", &manifest()).unwrap(),
        receipt
    );
}
