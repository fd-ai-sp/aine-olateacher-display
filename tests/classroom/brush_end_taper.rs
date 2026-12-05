use crate::{
    Drawable, Engine,
    engine::{EngineSnapshot, EngineTask},
    pens::PenStyle,
    strokes::Stroke,
};
use p2d::bounding_volume::Aabb;
use p2d::math::Vector2;
use rnote_compose::{
    builders::PenPathBuilderType, penevent::PenEvent, penpath::Element, style::PressureCurve,
};
use std::time::{Duration, Instant};

fn brush_engine(builder: PenPathBuilderType) -> Engine {
    let mut engine = Engine::default();
    {
        let mut config = engine.config.write();
        let brush = &mut config.pens_config.brush_config;
        brush.builder_type = builder;
        brush.solid_options.stroke_width = 20.;
        brush.solid_options.pressure_curve = PressureCurve::Linear;
    }
    let _ = engine.camera_set_size(Vector2::new(800., 600.));
    let _ = engine.change_pen_style(PenStyle::Brush);
    engine
}

fn draw_stroke(engine: &mut Engine, step_ms: u64, lift_delay_ms: u64) {
    let start = Instant::now();
    for i in 0u32..=6 {
        let pos = Vector2::new(20. + f64::from(i) * 16., 24.);
        let pressure = if i <= 1 { 0.8 } else { 0.6 };
        let _ = engine.handle_pen_event(
            PenEvent::Down {
                element: Element::new(pos, pressure),
                modifier_keys: Default::default(),
            },
            None,
            start + Duration::from_millis(u64::from(i) * step_ms),
        );
    }
    let _ = engine.handle_pen_event(
        PenEvent::Up {
            element: Element::new(Vector2::new(116., 24.), 0.6),
            modifier_keys: Default::default(),
        },
        None,
        start + Duration::from_millis(6 * step_ms + lift_delay_ms),
    );
}

fn stroke_widths(stroke: &Stroke) -> [usize; 3] {
    let mut image = cairo::ImageSurface::create(cairo::Format::ARgb32, 144, 48).unwrap();
    {
        let context = cairo::Context::new(&image).unwrap();
        stroke.draw_to_cairo(&context, 1.).unwrap();
    }
    let stride = image.stride() as usize;
    let pixels = image.data().unwrap();
    [26, 56, 113].map(|x| {
        pixels
            .chunks_exact(stride)
            .filter(|row| row[x * 4 + 3] > 127)
            .count()
    })
}

#[test]
fn faster_lift_narrows_only_the_tail_and_keeps_pressure_width() {
    let widths_at_speed = |builder, step_ms, lift_delay_ms| {
        let mut engine = brush_engine(builder);
        draw_stroke(&mut engine, step_ms, lift_delay_ms);
        let snapshot = engine.take_snapshot();
        assert_eq!(snapshot.stroke_components.len(), 1);
        stroke_widths(snapshot.stroke_components.values().next().unwrap())
    };

    for builder in [
        PenPathBuilderType::Simple,
        PenPathBuilderType::Curved,
        PenPathBuilderType::Modeled,
    ] {
        let slow = widths_at_speed(builder, 125, 2);
        let brisk = widths_at_speed(builder, 35, 2);
        let fast = widths_at_speed(builder, 10, 2);
        assert_eq!(slow, [16, 12, 12], "{builder:?}");
        assert_eq!(&brisk[..2], &slow[..2], "{builder:?}");
        assert_eq!(&fast[..2], &slow[..2], "{builder:?}");
        assert!(
            slow[2] > brisk[2] && brisk[2] > fast[2] && fast[2] <= 2,
            "{builder:?}: tail widths from slow to fast were {slow:?}, {brisk:?}, {fast:?}"
        );
        assert_eq!(
            widths_at_speed(builder, 10, 140),
            slow,
            "{builder:?}: a pause cancels the taper"
        );
    }
}

#[test]
fn tapered_stroke_keeps_its_widths_through_undo_redo_and_reopen() {
    let mut engine = brush_engine(PenPathBuilderType::Simple);
    engine
        .config
        .write()
        .pens_config
        .brush_config
        .solid_options
        .pressure_curve = PressureCurve::Const;
    let _ = engine.record(Instant::now());
    draw_stroke(&mut engine, 10, 2);

    let key = engine.store.stroke_keys_as_rendered()[0];
    let widths = stroke_widths(&engine.store.get_stroke_arc(key).unwrap());
    assert_eq!(&widths[..2], &[20, 20]);
    assert!(
        widths[2] <= 2,
        "a fixed-width pen can still taper at the end"
    );
    let _ = engine.undo(Instant::now());
    assert!(engine.store.stroke_keys_as_rendered().is_empty());
    let _ = engine.redo(Instant::now());
    assert_eq!(
        stroke_widths(&engine.store.get_stroke_arc(key).unwrap()),
        widths
    );

    let saved = futures::executor::block_on(engine.save_as_rnote_bytes("收尖.olabn".into()))
        .unwrap()
        .unwrap();
    let snapshot =
        futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(saved)).unwrap();
    let stroke = snapshot.stroke_components.get(key).unwrap();
    assert_eq!(stroke_widths(stroke), widths);
    let Stroke::BrushStroke(stroke) = stroke.as_ref() else {
        panic!("the reopened document should contain an editable brush stroke");
    };
    assert_eq!(stroke.path.start.pressure, 0.8);
    assert_eq!(stroke.path.segments.last().unwrap().end().pressure, 0.6);
}

#[test]
fn erasing_an_earlier_segment_keeps_the_remaining_tail() {
    let mut engine = brush_engine(PenPathBuilderType::Simple);
    draw_stroke(&mut engine, 10, 2);
    let key = engine.store.stroke_keys_as_rendered()[0];
    let original_tail = stroke_widths(&engine.store.get_stroke_arc(key).unwrap())[2];
    let area = Aabb::new(Vector2::new(49., 23.), Vector2::new(51., 25.));
    let _ = engine
        .store
        .split_colliding_strokes(area, engine.camera.viewport());
    let tail = engine
        .store
        .stroke_keys_as_rendered()
        .into_iter()
        .filter_map(|key| engine.store.get_stroke_arc(key))
        .find(|stroke| {
            matches!(
                stroke.as_ref(),
                Stroke::BrushStroke(brush)
                if brush.path.segments.last().is_some_and(|last| last.end().pos.x == 116.)
            )
        })
        .expect("erasing the body should keep the final section");
    assert_eq!(stroke_widths(&tail)[2], original_tail);
}

#[test]
#[ignore = "manual comparison before and after changing the pen event path"]
fn measure_modeled_brush_input() {
    let mut round_times = Vec::new();
    for round in 0..7 {
        let mut engine = brush_engine(PenPathBuilderType::Modeled);
        let mut tasks = engine.take_engine_tasks_rx().unwrap();
        let mut movement = Duration::ZERO;
        let mut release = Duration::ZERO;
        let start = Instant::now();
        for row in 0..12 {
            let stroke_start = start + Duration::from_secs(row);
            let y = 24. + row as f64 * 26.;
            let began = Instant::now();
            for i in 0u32..64 {
                let x = 20. + f64::from(i) * 3.5;
                let pressure = 0.6 + (f64::from(i) / 8.).sin() * 0.15;
                let _ = engine.handle_pen_event(
                    PenEvent::Down {
                        element: Element::new(Vector2::new(x, y), pressure),
                        modifier_keys: Default::default(),
                    },
                    None,
                    stroke_start + Duration::from_millis(u64::from(i) * 8),
                );
            }
            movement += began.elapsed();
            let began = Instant::now();
            let _ = engine.handle_pen_event(
                PenEvent::Up {
                    element: Element::new(Vector2::new(240.5, y), 0.6),
                    modifier_keys: Default::default(),
                },
                None,
                stroke_start + Duration::from_millis(508),
            );
            release += began.elapsed();
            while !matches!(
                futures::executor::block_on(tasks.recv()).unwrap(),
                EngineTask::UpdateStrokeWithImages { .. }
            ) {}
        }
        if round > 0 {
            round_times.push((movement, release));
        }
    }
    let median = |select: fn(&(Duration, Duration)) -> Duration| {
        let mut values: Vec<_> = round_times.iter().map(select).collect();
        values.sort_unstable();
        values[values.len() / 2].as_secs_f64() * 1_000_000.
    };
    println!(
        "median per input {:.2} us, per release {:.2} us (12 modeled strokes, 64 points each)",
        median(|time| time.0) / (12. * 64.),
        median(|time| time.1) / 12.,
    );
}
