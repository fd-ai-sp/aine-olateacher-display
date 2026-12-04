use super::*;

#[test]
fn appending_a_page_preserves_old_evenly_spaced_pages_and_the_current_view() {
    let mut engine = Engine::default();
    let _ = engine.set_doc_layout(Layout::Infinite);
    engine.document.classroom_page_count = Some(3);
    let height = engine.document.config.format.height();

    let _ = go_to_page(&mut engine, 2);
    assert_eq!(page_counts(&engine), (2, 3));
    assert_eq!(engine.camera.viewport().mins.y, 2. * height);

    let target = Vector2::new(0., height * 7.);
    for _ in 0..4 {
        let _ = engine.camera_set_offset_expand(target);
    }
    let viewport = engine.camera.viewport();
    assert_eq!(page_counts(&engine), (2, 3));
    let flags = add_page(&mut engine);
    assert!(flags.store_modified);
    assert_eq!(page_counts(&engine), (2, 4));
    assert_eq!(engine.camera.viewport(), viewport);

    let _ = go_to_page(&mut engine, 3);
    assert_eq!(page_counts(&engine), (3, 4));
    assert!(engine.camera.viewport().mins.y >= viewport.maxs.y);
    let _ = go_to_page(&mut engine, 1);
    assert_eq!(page_counts(&engine), (1, 4));
    assert_eq!(engine.camera.viewport().mins.y, height);
}
use crate::{engine::EngineSnapshot, strokes::Stroke};

#[test]
fn erased_filled_shape_keeps_its_cutout_in_the_native_page() {
    let scene = serde_json::json!({"page":1,"pages":[{"items":[]},{"items":[{
        "id":7,"type":"shape","kind":"rect","color":"#123456","fill":"#ffdd22",
        "pts":[{"x":100,"y":20},{"x":220,"y":20},{"x":220,"y":120},{"x":100,"y":120}],
        "cutFrame":[120,0,0,100,100,20],"cutouts":[[[0.4,0.4],[0.6,0.4],[0.6,0.6],[0.4,0.6]]]
    }]}]});
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("填充擦除.rnote");
    save(&file, &scene, &[None, None], &|_| {
        anyhow::bail!("unexpected bitmap")
    })
    .unwrap();
    let snap = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
        std::fs::read(&file).unwrap(),
    ))
    .unwrap();
    let Stroke::VectorImage(vector) = snap.stroke_components.values().next().unwrap().as_ref()
    else {
        panic!("expected an editable masked vector");
    };
    let raster = vector.gen_svg().unwrap().gen_image(1.).unwrap();
    let alpha = |x: u32| {
        raster.data.as_ref()[((raster.pixel_height / 2 * raster.pixel_width + x) * 4 + 3) as usize]
    };
    assert_eq!(
        alpha(raster.pixel_width / 2),
        0,
        "the erased center is transparent on page two"
    );
    assert!(
        alpha(raster.pixel_width / 4) > 240,
        "the neighboring fill survives native rendering"
    );
    assert_eq!(open(&file).unwrap().0, scene);
}

#[test]
fn tool_styles_and_text_save_as_editable_native_strokes() {
    let scene = serde_json::json!({"page":0,"pages":[{"items":[
        {"id":1,"type":"ink","brush":"textured","seed":17,"density":6.0,"pressureCurve":"sqrt","width":8,"color":"#123456","pts":[{"x":5,"y":10,"pressure":0.3},{"x":50,"y":10,"pressure":0.8}]},
        {"id":2,"type":"ink","brush":"marker","width":14,"color":"#abcd12","pts":[{"x":8,"y":20},{"x":80,"y":20}]},
        {"id":3,"type":"shape","kind":"line","shapeStyle":"rough","color":"#345612","pts":[{"x":6,"y":30},{"x":72,"y":30}]},
        {"id":4,"type":"text","text":"公式 ∠B","textStyle":{"family":"Microsoft YaHei","size":28,"bold":true,"underline":true,"align":"center"},"color":"#123456","pts":[{"x":9,"y":40},{"x":290,"y":88}]}
    ]}]});
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("课堂工具.rnote");
    save(&file, &scene, &[None], &|_| {
        anyhow::bail!("unexpected bitmap")
    })
    .unwrap();
    let snap = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
        std::fs::read(&file).unwrap(),
    ))
    .unwrap();
    let entries: Vec<_> = snap
        .stroke_components
        .values()
        .map(|s| s.as_ref())
        .collect();
    assert!(entries.iter().any(|s| matches!(s, Stroke::BrushStroke(b) if matches!(&b.style, Style::Textured(t) if t.seed == Some(17) && t.density == 6.0) && b.path.start.pressure == 0.3)));
    assert!(entries.iter().any(|s| matches!(s, Stroke::BrushStroke(b) if b.style.stroke_color().is_some_and(|c| c.a < 0.6) && b.style.stroke_width() == 14.0)));
    assert!(
        entries
            .iter()
            .any(|s| matches!(s, Stroke::ShapeStroke(s) if matches!(s.style, Style::Rough(_))))
    );
    assert!(entries.iter().any(|s| matches!(s, Stroke::TextStroke(t) if t.text == "公式 ∠B" && t.text_style.font_weight == 700 && t.text_style.ranged_text_attributes.len() == 1)));
    assert_eq!(open(&file).unwrap().0, scene);
}

#[test]
fn erased_grid_fragments_keep_their_width_in_native_ink() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("fragments.rnote");
    let scene = serde_json::json!({"page":0,"pages":[{"items":[
        {"id":1,"type":"ink","color":"#177a5c","width":2.3,"pts":[{"x":10,"y":20},{"x":40,"y":20}]},
        {"id":2,"type":"ink","color":"#177a5c","pts":[{"x":60,"y":20},{"x":90,"y":20}]}
    ]}]});
    save(&file, &scene, &[None], &|_| {
        anyhow::bail!("unexpected image")
    })
    .unwrap();
    let snap = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
        std::fs::read(&file).unwrap(),
    ))
    .unwrap();
    let mut widths: Vec<_> = snap
        .stroke_components
        .values()
        .map(|s| match s.as_ref() {
            Stroke::BrushStroke(ink) => ink.style.stroke_width(),
            _ => panic!("expected native ink"),
        })
        .collect();
    widths.sort_by(f64::total_cmp);
    assert_eq!(widths, vec![2.3, 4.1]);
    assert_eq!(open(&file).unwrap().0, scene);
}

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
fn school_geometry_round_trip_keeps_variants_and_the_native_outline_of_every_card() {
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("课堂几何.rnote");
    let mut items = Vec::new();
    let mut count = 0;
    for (i, t) in school::CATALOG.iter().enumerate() {
        let variant = t.variants.len() - 1;
        let paths = &t.variants[variant];
        let corners = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let vertices = if t.form == school::Form::Polygon {
            &paths[0][..paths[0].len() - 1]
        } else if t.key == "polyline" {
            &paths[0]
        } else {
            &corners[..]
        };
        let pts: Vec<_> = vertices
            .iter()
            .map(|[x, y]| json!({"x":41.+145.*x-12.*y,"y":52.+35.*x+100.*y}))
            .collect();
        items.push(json!({"id":i+1,"type":"shape","kind":t.key,"variant":variant,"color":"#254130","pts":pts}));
        count += if t.form == school::Form::Polygon || t.key == "polyline" {
            1
        } else {
            paths.len()
        };
    }
    let scene = json!({"page":1,"pages":[{"items":[]},{"items":items}]});
    save(&file, &scene, &[None, None], &|_| {
        anyhow::bail!("unexpected bitmap")
    })
    .unwrap();
    let reopened = open(&file).unwrap().0;
    for (a, b) in reopened["pages"][1]["items"]
        .as_array()
        .unwrap()
        .iter()
        .zip(scene["pages"][1]["items"].as_array().unwrap())
    {
        assert_eq!(a["kind"], b["kind"]);
        assert_eq!(a["variant"], b["variant"]);
        for (p, q) in a["pts"]
            .as_array()
            .unwrap()
            .iter()
            .zip(b["pts"].as_array().unwrap())
        {
            for axis in ["x", "y"] {
                assert!((p[axis].as_f64().unwrap() - q[axis].as_f64().unwrap()).abs() < 1e-8);
            }
        }
    }
    let native = futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(
        std::fs::read(file).unwrap(),
    ))
    .unwrap();
    assert_eq!(native.stroke_components.len(), count);
    assert!(
        native
            .stroke_components
            .values()
            .all(|s| matches!(s.as_ref(), Stroke::ShapeStroke(_)))
    );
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

#[test]
fn old_classroom_board_can_be_edited_and_resaved_by_the_native_editor() {
    let scene = serde_json::json!({"page":1,"pages":[{"items":[]},{"items":[
        {"id":1,"type":"shape","kind":"triangle","color":"#2e4438",
         "pts":[{"x":100,"y":23},{"x":40,"y":90},{"x":160,"y":90}]},
        {"id":2,"type":"text","text":"原有板书","color":"#123456",
         "pts":[{"x":9,"y":140},{"x":290,"y":188}]}
    ]}]});
    let bytes = encode(&scene, &[None, None], &|_| anyhow::bail!("no bitmap")).unwrap();
    let snapshot =
        futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(bytes)).unwrap();
    // The old UI supplied its own paper while the snapshot held Rnote defaults.
    assert_eq!(
        snapshot.document.config.background.pattern_size,
        Vector2::splat(22.)
    );
    assert!(!snapshot.document.config.format.show_origin_indicator);
    let mut editor = Engine::default();
    let _ = editor.load_snapshot(snapshot);
    let _ = editor.insert_text(
        "原生编辑后".to_owned(),
        Some(Vector2::new(120., HEIGHT + 240.)),
    );
    let bytes = futures::executor::block_on(editor.save_as_rnote_bytes("复验.rnote".to_owned()))
        .unwrap()
        .unwrap();
    let reopened =
        futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(bytes)).unwrap();
    let objects: Vec<_> = reopened
        .stroke_components
        .values()
        .map(|s| s.as_ref())
        .collect();
    assert!(objects.iter().any(|s| matches!(s, Stroke::ShapeStroke(_))));
    for text in ["原有板书", "原生编辑后"] {
        assert!(
            objects
                .iter()
                .any(|s| matches!(s, Stroke::TextStroke(s) if s.text == text))
        );
    }
    assert_eq!(reopened.document.height, 2. * HEIGHT);
}

#[test]
fn placing_native_catalog_components_preserves_geometry_and_undo() {
    let mut editor = Engine::default();
    let center = Vector2::new(120., 160.);
    for (key, minimum) in [("triangle", 1), ("grid", 9), ("cubbez", 1), ("sphere", 1)] {
        let _ = editor
            .insert_classroom_component(key, center, 100.)
            .unwrap();
        let snapshot = editor.take_snapshot();
        assert!(
            snapshot
                .stroke_components
                .values()
                .filter(|s| matches!(s.as_ref(), Stroke::ShapeStroke(_)))
                .count()
                >= minimum,
            "{key}"
        );
        let _ = editor.undo(std::time::Instant::now());
        assert!(
            editor.take_snapshot().stroke_components.is_empty(),
            "{key} should undo in one step"
        );
    }
}
