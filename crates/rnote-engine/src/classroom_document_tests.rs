use super::*;
use crate::{engine::EngineSnapshot, strokes::Stroke};

#[test]
fn native_board_round_trip_preserves_editable_objects_and_pages() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("板书.rnote");
    let scene = serde_json::json!({"page":1,"pages":[{"lesson":false,"items":[]},{"lesson":false,"items":[
        {"id":4,"type":"shape","kind":"triangle","color":"#2e4438","pts":[{"x":100,"y":23},{"x":40,"y":90},{"x":160,"y":90}]}
    ]}]});
    save(&file, &scene, &[None, None], &|_| {
        anyhow::bail!("no bitmap")
    })
    .unwrap();
    let snap = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
        std::fs::read(&file).unwrap(),
    ))
    .unwrap();
    assert!(
        snap.stroke_components
            .values()
            .any(|s| matches!(s.as_ref(), Stroke::ShapeStroke(_)))
    );
    assert!(is_classroom_file(&file));
    assert_eq!(open(&file).unwrap().0, scene);
    let broken = serde_json::json!({"page":0,"pages":[{"lesson":false,"items":[{"id":1,"type":"image","asset":"missing","pts":[{"x":0,"y":0},{"x":32,"y":32}]}]}]});
    assert!(save(&file, &broken, &[None], &|_| anyhow::bail!("missing image")).is_err());
    assert_eq!(open(&file).unwrap().0, scene);
}
