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

#[test]
fn catalog_components_round_trip_as_editable_shapes_on_their_page() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("组件.rnote");
    // The grid and axes are each one classroom object backed by multiple native lines.
    let cases = [
        ("line", 2, "line", 1),
        ("arrow", 2, "arrow", 1),
        ("rect", 4, "rect", 1),
        ("ellipse", 2, "ellipse", 1),
        ("polyline", 4, "polyline", 1),
        ("polygon", 4, "polygon", 1),
        ("foci_ellipse", 3, "ellipse", 1),
        ("quadbez", 3, "quadbez", 1),
        ("cubbez", 4, "cubbez", 1),
        ("grid", 4, "line", 9),
        ("coord_system_2d", 4, "line", 2),
        ("quadrant_coord_system_2d", 4, "line", 2),
        ("coord_system_3d", 4, "line", 3),
        ("triangle", 3, "polygon", 1),
        ("circle", 2, "ellipse", 1),
        ("rect", 4, "rect", 1),
    ];
    for (kind, count, expected, lines) in cases {
        let points = [(10., 20.), (60., 20.), (60., 70.), (10., 70.)];
        let pts: Vec<_> = points[..count]
            .iter()
            .map(|(x, y)| serde_json::json!({"x":x,"y":y}))
            .collect();
        let scene = serde_json::json!({"page":1,"pages":[{"items":[]},{"items":[
            {"id":9,"type":"shape","kind":kind,"color":"#2e4438","pts":pts}
        ]}]});
        save(&file, &scene, &[None, None], &|_| {
            anyhow::bail!("unexpected image")
        })
        .unwrap_or_else(|e| panic!("saving {kind}: {e}"));
        assert_eq!(open(&file).unwrap().0, scene, "{kind}");
        let snap = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
            std::fs::read(&file).unwrap(),
        ))
        .unwrap();
        assert_eq!(snap.stroke_components.len(), lines, "{kind}");
        for entry in snap.stroke_components.values() {
            let Stroke::ShapeStroke(s) = entry.as_ref() else {
                panic!("{kind} lost native geometry")
            };
            assert!(
                serde_json::to_value(&s.shape)
                    .unwrap()
                    .get(expected)
                    .is_some(),
                "{kind}"
            );
            if let Shape::Line(line) = &s.shape {
                assert!(
                    line.start.y >= HEIGHT && line.end.y >= HEIGHT,
                    "{kind} page offset"
                );
            }
        }
    }
}

#[test]
fn malformed_component_cannot_replace_a_saved_board() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("板书.rnote");
    let valid = serde_json::json!({"page":0,"pages":[{"items":[]}]});
    let no_image = |_: &str| anyhow::bail!("unexpected image");
    save(&file, &valid, &[None], &no_image).unwrap();
    for kind in ["cubbez", "quadbez", "grid", "foci_ellipse"] {
        let broken = serde_json::json!({"page":0,"pages":[{"items":[{
            "id":1,"type":"shape","kind":kind,"pts":[{"x":1,"y":1},{"x":2,"y":2}],"color":"#21483c"
        }]}]});
        assert!(save(&file, &broken, &[None], &no_image).is_err());
        assert_eq!(open(&file).unwrap().0, valid);
    }
}
