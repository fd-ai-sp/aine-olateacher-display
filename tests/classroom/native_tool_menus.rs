use super::*;
use crate::RnApp;
use gtk4::gio;
use gtk4::glib::translate::{IntoGlib, ToGlibPtr, from_glib_full};
use std::ffi::{CString, c_char};

fn widgets(root: &impl IsA<gtk::Widget>) -> Vec<gtk::Widget> {
    let mut pending = vec![root.as_ref().clone()];
    let mut result = Vec::new();
    while let Some(widget) = pending.pop() {
        let mut child = widget.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            pending.push(current);
        }
        result.push(widget);
    }
    result
}

fn iterate() {
    let context = glib::MainContext::default();
    for _ in 0..100 {
        if !context.iteration(false) {
            break;
        }
    }
}

fn capture_preview(window: &(impl IsA<gtk::Widget> + IsA<gtk::Native>), name: &str) {
    capture_preview_at_scale(window, name, 1.);
}

fn capture_preview_at_scale(
    window: &(impl IsA<gtk::Widget> + IsA<gtk::Native>),
    name: &str,
    scale: f32,
) {
    capture_native_region(window, name, scale, None);
}

fn capture_native_region(
    window: &(impl IsA<gtk::Widget> + IsA<gtk::Native>),
    name: &str,
    scale: f32,
    region: Option<&gtk::Widget>,
) {
    let Some(directory) = std::env::var_os("OLA_TEST_PREVIEWS") else {
        return;
    };
    std::thread::sleep(std::time::Duration::from_millis(60));
    iterate();
    let snapshot = gtk::Snapshot::new();
    snapshot.scale(scale, scale);
    gtk::WidgetPaintable::new(Some(window)).snapshot(
        &snapshot,
        f64::from(window.width()),
        f64::from(window.height()),
    );
    let node = snapshot
        .to_node()
        .expect("a mapped native window can be captured");
    let viewport = region.map(|widget| {
        let bounds = widget.compute_bounds(window).unwrap();
        gtk::graphene::Rect::new(
            (bounds.x() * scale).round(),
            (bounds.y() * scale).round(),
            (bounds.width() * scale).round(),
            (bounds.height() * scale).round(),
        )
    });
    window
        .renderer()
        .unwrap()
        .render_texture(&node, viewport.as_ref())
        .save_to_png(std::path::PathBuf::from(directory).join(name))
        .unwrap();
}

fn popover(anchor: &impl IsA<gtk::Button>) -> gtk::Box {
    let window = anchor
        .as_ref()
        .root()
        .unwrap()
        .downcast::<RnAppWindow>()
        .unwrap();
    widgets(&window)
        .into_iter()
        .find(|widget| widget.widget_name() == "ola-tool-popup")
        .and_downcast::<gtk::Box>()
        .filter(|popup| popup.is_visible())
        .expect("the dock trigger must open its floating menu on the first click")
}

fn has_accessible_label(widget: &impl IsA<gtk::Accessible>, label: &str) -> bool {
    // gtk-rs exposes the property presence check, but not GTK's variadic value check.
    unsafe extern "C" {
        fn gtk_test_accessible_check_property(
            accessible: *mut gtk::ffi::GtkAccessible,
            property: gtk::ffi::GtkAccessibleProperty,
            ...
        ) -> *mut c_char;
    }
    let widget = widget.as_ref();
    let property = gtk::AccessibleProperty::Label;
    if !gtk::test_accessible_has_property(widget, property) {
        return false;
    }
    let label = CString::new(label).unwrap();
    // A Label is a string property. GTK returns an owned mismatch string or null.
    let mismatch: Option<glib::GString> = unsafe {
        from_glib_full(gtk_test_accessible_check_property(
            widget.to_glib_none().0,
            property.into_glib(),
            label.as_ptr(),
        ))
    };
    mismatch.is_none()
}

fn find_button(root: &impl IsA<gtk::Widget>, label: &str) -> Option<gtk::Button> {
    widgets(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| {
            button.label().as_deref() == Some(label)
                || button.child().is_some_and(|child| {
                    widgets(&child).into_iter().any(|child| {
                        child
                            .downcast::<gtk::Label>()
                            .is_ok_and(|value| value.label() == label)
                    })
                })
                || has_accessible_label(button, label)
        })
}

fn press(root: &impl IsA<gtk::Widget>, label: &str) {
    let button =
        find_button(root, label).unwrap_or_else(|| panic!("missing enabled tool option {label}"));
    assert!(button.is_sensitive(), "{label} must be enabled");
    button.emit_clicked();
    iterate();
}

fn choose(root: &gtk::Box, name: &str, index: u32) {
    let item = widgets(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::DropDown>().ok())
        .find(|field| has_accessible_label(field, name))
        .unwrap_or_else(|| panic!("missing dock setting {name}"));
    item.set_selected(index);
    iterate();
}

fn named(window: &RnAppWindow, id: &str) -> gtk::Button {
    widgets(window)
        .into_iter()
        .find(|widget| widget.widget_name() == id)
        .unwrap()
        .downcast()
        .unwrap()
}

fn assert_no_hover_tooltips(root: &impl IsA<gtk::Widget>) {
    let tips: Vec<_> = widgets(root)
        .into_iter()
        .filter(|widget| widget.is_visible() && widget.has_tooltip())
        .map(|widget| widget.tooltip_text())
        .collect();
    assert!(
        tips.is_empty(),
        "touch controls still show hover tooltips: {tips:?}"
    );
}

fn exercise_touch_input(app: &RnApp) {
    use crate::canvas::{TouchPhase, TouchSample};
    use adw::subclass::prelude::ObjectSubclassIsExt;
    use p2d::bounding_volume::BoundingVolume;
    use rnote_compose::{penevent::PenEvent, penpath::Element, shapes::Shapeable};
    use rnote_engine::{Drawable, engine::EngineSnapshot, pens::PenMode, strokes::Stroke};
    use std::time::{Duration, Instant};

    // Existing classrooms can have a saved setting from before finger drawing was available.
    app.app_settings()
        .unwrap()
        .set_boolean("touch-drawing", false)
        .unwrap();
    let window = RnAppWindow::new(app.upcast_ref());
    window.init(true);
    window.set_default_size(760, 600);
    window.present();
    wait_for(|| {
        widgets(&window)
            .into_iter()
            .find(|widget| widget.has_css_class("ola-dock") && widget.has_css_class("compact"))
    });
    let wrapper = window.active_tab_wrapper().unwrap();
    let canvas = wrapper.canvas();
    let pinch = &wrapper.imp().canvas_zoom_gesture;
    assert!(
        canvas.touch_drawing(),
        "the classroom canvas must accept single-touch drawing without a setup step"
    );
    assert_eq!(
        pinch.propagation_phase(),
        gtk::PropagationPhase::Capture,
        "two-finger zoom must still reach the classroom canvas"
    );

    let check_target = |button: &gtk::Button| {
        let bounds = wait_for(|| {
            (button.is_mapped() && button.width() > 0 && button.height() > 0)
                .then(|| button.compute_bounds(&window))
                .flatten()
        });
        assert!(
            bounds.width() >= 48. && bounds.height() >= 48.,
            "touch target {:?} is {} x {}",
            button.label(),
            bounds.width(),
            bounds.height(),
        );
    };
    let fit = window.overlays().penpicker().geometry_button();
    check_target(&fit);
    assert!(widgets(&fit).into_iter().any(|widget| {
        widget
            .downcast::<gtk::Label>()
            .is_ok_and(|label| label.label() == "框选转图")
    }));
    let ink = named(&window, "ola-ink-trigger");
    ink.emit_clicked();
    iterate();
    let palette = popover(&ink);
    check_target(&find_button(&palette, "墨黑").unwrap());
    check_target(&find_button(&palette, "自选笔色").unwrap());
    capture_preview(&window, "native-touch-palette.png");
    ink.emit_clicked();
    iterate();

    let center = canvas.engine_ref().camera.viewport().center();
    let sample = |id, phase, offset| {
        let pos = center + offset;
        canvas.handle_touch_sample(
            id,
            phase,
            Some(TouchSample::new(pos, pos, None, Instant::now())),
            Default::default(),
        );
    };
    let drag = |id, from: Vector2, to: Vector2| {
        sample(id, TouchPhase::Begin, from);
        for step in 1..=12 {
            sample(id, TouchPhase::Update, from.lerp(to, f64::from(step) / 12.));
        }
        sample(id, TouchPhase::End, to);
        iterate();
    };
    let stroke_count = || canvas.engine_ref().take_snapshot().stroke_components.len();
    // Replay a pinch that begins with a little motion in the first contact.
    sample(1, TouchPhase::Begin, Vector2::ZERO);
    sample(1, TouchPhase::Update, Vector2::new(2., 0.));
    assert!(canvas.reserve_touch_for_gesture());
    sample(1, TouchPhase::End, Vector2::new(12., 0.));
    assert_eq!(stroke_count(), 0, "a pinch must not leave a dot or stroke");

    let display = || {
        let menu = open_more(&window);
        press(&menu, "触屏与视图");
        menu
    };
    let menu = display();
    for name in ["缩小", "重置缩放", "放大"] {
        check_target(&find_button(&menu, name).unwrap());
    }
    capture_preview(&window, "native-touch-view.png");
    press(&menu, "放大");
    wait_for(|| (canvas.engine_ref().camera.total_zoom() > 1.).then_some(()));
    press(&display(), "重置缩放");
    wait_for(|| ((canvas.engine_ref().camera.total_zoom() - 1.).abs() < 1e-6).then_some(()));
    press(&display(), "缩小");
    wait_for(|| (canvas.engine_ref().camera.total_zoom() < 1.).then_some(()));
    press(&display(), "重置缩放");
    wait_for(|| ((canvas.engine_ref().camera.total_zoom() - 1.).abs() < 1e-6).then_some(()));

    // A second contact during a deliberate drag cannot erase or resize the board.
    let from = Vector2::new(-120., 95.);
    sample(3, TouchPhase::Begin, from);
    sample(3, TouchPhase::Update, from + Vector2::new(28., 0.));
    assert!(!canvas.reserve_touch_for_gesture());
    sample(4, TouchPhase::Begin, from + Vector2::new(0., 28.));
    sample(4, TouchPhase::End, from + Vector2::new(100., 28.));
    sample(3, TouchPhase::End, from + Vector2::new(55., 0.));
    assert_eq!(stroke_count(), 1, "only the deliberate contact writes");
    window.set_pen_style(PenStyle::Eraser);
    let erase_from = from - Vector2::new(8., 0.);
    let erase_to = from + Vector2::new(62., 0.);
    sample(5, TouchPhase::Begin, from);
    assert!(canvas.reserve_touch_for_gesture());
    sample(5, TouchPhase::End, from);
    assert_eq!(
        stroke_count(),
        1,
        "starting a pinch cannot erase existing ink"
    );
    drag(6, erase_from, erase_to);
    assert_eq!(stroke_count(), 0, "a single finger can erase");

    let pen_drag = |from: Vector2, to: Vector2| {
        let points = (0..=12).map(|n| PenEvent::Down {
            element: Element::new(center + from.lerp(to, f64::from(n) / 12.), 0.6),
            modifier_keys: Default::default(),
        });
        for event in points.chain(std::iter::once(PenEvent::Up {
            element: Element::new(center + to, 0.),
            modifier_keys: Default::default(),
        })) {
            let (_, flags) =
                canvas
                    .engine_mut()
                    .handle_pen_event(event, Some(PenMode::Pen), Instant::now());
            canvas.emit_handle_widget_flags(flags);
        }
    };
    window.set_pen_style(PenStyle::Brush);
    pen_drag(from, from + Vector2::new(55., 0.));
    assert_eq!(
        stroke_count(),
        1,
        "pen input writes with the selected brush"
    );
    window.set_pen_style(PenStyle::Eraser);
    pen_drag(erase_from, erase_to);
    assert_eq!(stroke_count(), 0, "pen input follows the selected eraser");

    window.set_pen_style(PenStyle::Brush);
    let left = Vector2::new(-105., 45.);
    let top = Vector2::new(0., -95.);
    let right = Vector2::new(105., 45.);
    drag(7, left, top);
    drag(8, top, right);
    drag(9, right, left);
    fit.emit_clicked();
    drag(10, Vector2::new(-150., -140.), Vector2::new(150., 90.));
    let snapshot = canvas.engine_ref().take_snapshot();
    assert_eq!(snapshot.stroke_components.len(), 1);
    assert!(
        snapshot
            .stroke_components
            .values()
            .any(|stroke| matches!(&**stroke, Stroke::ShapeStroke(_)))
    );
    assert!(!canvas.engine_ref().nothing_selected());

    sample(11, TouchPhase::Begin, Vector2::new(-160., 105.));
    wrapper
        .imp()
        .touch_long_press_gesture
        .emit_by_name::<()>("pressed", &[&6_f64, &6_f64]);
    let clipboard = wait_for(|| {
        widgets(&window)
            .into_iter()
            .find(|widget| widget.widget_name() == "ola-tool-popup" && widget.is_mapped())
    });
    sample(11, TouchPhase::End, Vector2::new(-160., 105.));
    assert_eq!(stroke_count(), 1, "a long press leaves the board unchanged");
    let native = clipboard.native().unwrap();
    assert_eq!(native.surface(), gtk::prelude::NativeExt::surface(&window));
    for name in ["复制", "剪切", "粘贴"] {
        check_target(&find_button(&clipboard, name).unwrap());
    }
    assert_no_hover_tooltips(&clipboard);
    assert_no_hover_tooltips(&window.overlays().penpicker().toolbox());
    capture_preview(&window, "native-touch-clipboard.png");

    let group_bounds = || {
        canvas
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .values()
            .map(|stroke| stroke.bounds())
            .reduce(|a, b| a.merged(&b))
            .unwrap()
    };
    window.set_pen_style(PenStyle::Brush);
    drag(12, from, from + Vector2::new(55., 0.));
    window.set_pen_style(PenStyle::Selector);
    let flags = canvas.engine_mut().select_all_strokes();
    canvas.emit_handle_widget_flags(flags);
    let before = group_bounds();
    let near_corner = before.mins - center - Vector2::new(18., 0.);
    drag(13, near_corner, near_corner - Vector2::new(32., 25.));
    let after = group_bounds();
    assert!(
        after.extents().x > before.extents().x + 20.,
        "touching 18 px from a group corner must resize it"
    );

    window.set_pen_style(PenStyle::Brush);
    {
        let config = window.engine_config();
        let mut config = config.write();
        let brush = &mut config.pens_config.brush_config;
        brush.style = BrushStyle::Solid;
        brush.builder_type = PenPathBuilderType::Simple;
        brush.solid_options.stroke_width = 20.;
        brush.solid_options.pressure_curve = PressureCurve::Linear;
    }
    let pressure_start = center + Vector2::new(-90., -60.);
    let fast_start = pressure_start + Vector2::new(0., 36.);
    let trial_start = Instant::now();
    for (index, (origin, pixels_per_second)) in [(pressure_start, 100.), (fast_start, 1200.)]
        .into_iter()
        .enumerate()
    {
        let started = trial_start + Duration::from_secs(index as u64);
        for (phase, x, pressure) in [
            (TouchPhase::Begin, 0., 0.2),
            (TouchPhase::Update, 24., 0.2),
            (TouchPhase::Update, 48., 0.8),
            (TouchPhase::End, 52., 0.),
        ] {
            let pos = origin + Vector2::new(x, 0.);
            let time = started + Duration::from_secs_f64(x / pixels_per_second);
            canvas.handle_touch_sample(
                14 + index,
                phase,
                Some(TouchSample::new(pos, pos, Some(pressure), time)),
                Default::default(),
            );
        }
    }

    let context = glib::MainContext::default();
    let encoder = canvas.engine_ref().save_as_rnote_bytes("压感.olabn".into());
    let saved = context.block_on(encoder).unwrap().unwrap();
    let snapshot = context
        .block_on(EngineSnapshot::load_from_rnote_bytes(saved))
        .unwrap();
    let rendered_widths = |origin| {
        let brush = snapshot
            .stroke_components
            .values()
            .find_map(|stroke| match &**stroke {
                Stroke::BrushStroke(brush) if brush.path.start.pos.distance(origin) < 0.01 => {
                    Some(brush)
                }
                _ => None,
            })
            .expect("the pressure-changing touch is saved as one brush stroke");
        assert_eq!(brush.path.start.pressure, 0.1);
        assert_eq!(
            brush.path.segments.last().unwrap().end().pressure,
            0.4,
            "lifting a touch must keep its last contact pressure"
        );

        let mut raster = cairo::ImageSurface::create(cairo::Format::ARgb32, 60, 20).unwrap();
        {
            let paint = cairo::Context::new(&raster).unwrap();
            paint.translate(4. - brush.path.start.pos.x, 10. - brush.path.start.pos.y);
            brush.draw_to_cairo(&paint, 1.).unwrap();
        }
        let stride = raster.stride() as usize;
        let pixels = raster.data().unwrap();
        let width_at = |column: usize| {
            pixels
                .chunks_exact(stride)
                .filter(|row| row[column * 4 + 3] > 127)
                .count()
        };
        (width_at(16), width_at(54))
    };
    assert_eq!(rendered_widths(pressure_start), (2, 8));
    let fast = rendered_widths(fast_start);
    assert_eq!(fast.0, 2);
    assert!(fast.1 < 8, "a fast touch lift should also taper: {fast:?}");
    window.close_force();
    iterate();
}

#[test]
fn native_dock_popups_open_switch_and_apply_tool_settings() {
    if std::env::var_os("OLA_WHITEBOARD_DATA_DIR").is_none() {
        let data = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "appwindow::classroom_tools::tests::native_dock_popups_open_switch_and_apply_tool_settings",
                "--nocapture",
            ])
            .env("OLA_WHITEBOARD_DATA_DIR", data.path())
            .env("GTK_A11Y", "test")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    gtk::init().unwrap();
    adw::init().unwrap();
    crate::setup_gresources().unwrap();
    let app = RnApp::new();
    app.register(gio::Cancellable::NONE).unwrap();
    if std::env::var_os("OLA_TEST_NATIVE_LARGE_CONTROLS").is_some() {
        app.app_settings()
            .unwrap()
            .set_boolean(SIZE_KEY, true)
            .unwrap();
    }
    if std::env::var_os("OLA_TEST_NATIVE_STARTUP").is_some() {
        exercise_startup(&app);
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_TOUCH").is_some() {
        exercise_touch_input(&app);
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_INFINITE").is_some() {
        let preset = rnote_engine::document::DocumentConfig {
            layout: rnote_engine::document::Layout::FixedSize,
            ..Default::default()
        };
        app.app_settings()
            .unwrap()
            .set_string(
                "document-config-preset",
                &serde_json::to_string(&preset).unwrap(),
            )
            .unwrap();
    }
    let window = RnAppWindow::new(app.upcast_ref());
    window.init(true);
    window.set_default_size(1250, 760);
    window.present();
    iterate();
    for root in widgets(&window).into_iter().filter(|widget| {
        widget.has_css_class("ola-dock") || widget.has_css_class("ola-board-control")
    }) {
        assert_no_hover_tooltips(&root);
    }

    if std::env::var_os("OLA_TEST_NATIVE_MORE").is_some() {
        exercise_grouped_more(&window);
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_CLEAR_PAGE").is_some() {
        exercise_clear_page(&window);
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_PAGES").is_some() {
        exercise_page_controls(&window);
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_CATALOG").is_some() {
        exercise_component_preview(&window);
        let menu = open_more(&window);
        press(&menu, "触屏与视图");
        press(&menu, "56 寸");
        named(&window, "ola-more-trigger").emit_clicked();
        press(&open_more(&window), "组件库");
        let catalog = verify_catalog_layout(&window, 48.);
        capture_preview(&window, "native-compact-catalog-56.png");
        press(&catalog, "收起");
        assert!(!catalog.is_mapped());
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_TOAST").is_some() {
        exercise_toast_spacing(&window, "native-classroom-toast.png");
        window.close();
        iterate();

        let compact = RnAppWindow::new(app.upcast_ref());
        compact.init(true);
        compact.set_default_size(720, 640);
        compact.present();
        wait_for(|| {
            widgets(&compact)
                .into_iter()
                .find(|widget| widget.has_css_class("ola-dock") && widget.has_css_class("compact"))
        });
        exercise_toast_spacing(&compact, "native-classroom-toast-compact.png");
        compact.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_ROTATION").is_some() {
        exercise_rotation_at_paper_edge(&window);
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_DOCUMENT_MENU").is_some() {
        exercise_document_menu(&window);
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_AUTOSAVE").is_some() {
        exercise_exit(&window);
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_INFINITE").is_some() {
        exercise_infinite_canvas(&window);
        window.close();
        iterate();
        return;
    }
    if std::env::var_os("OLA_TEST_NATIVE_CLOUD").is_some() {
        let more_size = measure_more(&window);
        if std::env::var_os("OLA_TEST_NATIVE_PASSWORD").is_some() {
            exercise_password_login(&window);
        }
        exercise_cloud_board(&window, more_size);
        window.close();
        iterate();
        return;
    }

    exercise_fullscreen(&window);
    exercise_selection_cursor(&window);

    let picker = window.overlays().penpicker();
    let select = picker.selector_toggle();
    let brush = picker.brush_toggle();
    let eraser = picker.eraser_toggle();
    let ink = named(&window, "ola-ink-trigger");
    let more = named(&window, "ola-more-trigger");

    for (button, title) in [
        (select.clone().upcast::<gtk::Button>(), "选择"),
        (brush.clone().upcast(), "画笔"),
        (eraser.clone().upcast(), "橡皮"),
        (more.clone(), "更多"),
        (picker.undo_button(), "撤销"),
        (picker.redo_button(), "重做"),
        (named(&window, "ola-exit-trigger"), "退出白板"),
    ] {
        assert!(button.child().unwrap().is::<gtk::Image>());
        assert!(has_accessible_label(&button, title), "missing {title}");
    }
    assert!(has_accessible_label(
        &picker.geometry_button(),
        "框选转几何图"
    ));
    assert!(ink.child().unwrap().is::<gtk::DrawingArea>());
    capture_preview(&window, "native-classroom-icon-dock.png");

    for button in [
        select.upcast_ref::<gtk::Button>(),
        brush.upcast_ref(),
        &ink,
        eraser.upcast_ref(),
        &more,
    ] {
        button.emit_clicked();
        std::thread::sleep(std::time::Duration::from_millis(25));
        iterate();
        let visible = popover(button);
        assert_no_hover_tooltips(&visible);
        let menu = visible.compute_bounds(&window).unwrap();
        let anchor = button.compute_bounds(&window).unwrap();
        assert!(menu.height() > 8. && menu.y() + menu.height() <= anchor.y() + 1.);
        let option = widgets(&visible)
            .into_iter()
            .find(|w| w.is::<gtk::Button>() && w.is_mapped())
            .unwrap();
        let bounds = option.compute_bounds(&window).unwrap();
        let picked = window
            .pick(
                f64::from(bounds.x() + bounds.width() * 0.5),
                f64::from(bounds.y() + bounds.height() * 0.5),
                gtk::PickFlags::DEFAULT,
            )
            .unwrap();
        assert!(picked == option || picked.is_ancestor(&option));
        assert_eq!(
            widgets(&window)
                .into_iter()
                .filter(|w| w.widget_name() == "ola-tool-popup" && w.is_mapped())
                .count(),
            1,
            "switching tools must replace the previous popup"
        );
        button.emit_clicked();
        iterate();
        assert!(
            !visible.is_visible(),
            "clicking the same trigger closes its menu"
        );
    }

    select.emit_clicked();
    press(&popover(&select), "套索");
    assert_eq!(
        window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .style,
        SelectorStyle::Polygon
    );
    select.emit_clicked();
    press(&popover(&select), "选区操作");
    press(&popover(&select), "锁定比例");
    assert!(
        window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .resize_lock_aspectratio
    );

    brush.emit_clicked();
    press(&popover(&brush), "马克笔");
    assert_eq!(
        window.engine_config().read().pens_config.brush_config.style,
        BrushStyle::Marker
    );
    brush.emit_clicked();
    capture_preview(&window, "feedback-marker-native.png");
    press(&popover(&brush), "纹理笔");
    brush.emit_clicked();
    press(&popover(&brush), "粗线");
    press(&popover(&brush), "画笔设置");
    choose(&popover(&brush), "笔迹建模", 1);
    choose(&popover(&brush), "压感曲线", 2);
    choose(&popover(&brush), "颗粒分布", 1);
    {
        let cfg = window.engine_config();
        let config = cfg.read();
        let brush = &config.pens_config.brush_config;
        assert_eq!(brush.textured_options.stroke_width, 14.);
        assert!(matches!(brush.builder_type, PenPathBuilderType::Curved));
        assert!(matches!(
            brush.textured_options.pressure_curve,
            PressureCurve::Sqrt
        ));
        assert!(matches!(
            brush.textured_options.distribution,
            TexturedDotsDistribution::Uniform
        ));
    }

    ink.emit_clicked();
    press(&popover(&ink), "金黄");
    assert_eq!(
        window.overlays().colorpicker().stroke_color(),
        gdk::RGBA::parse("#d99a12").unwrap()
    );
    eraser.emit_clicked();
    press(&popover(&eraser), "分段擦");
    assert!(matches!(
        window
            .engine_config()
            .read()
            .pens_config
            .eraser_config
            .style,
        EraserStyle::SplitCollidingStrokes
    ));
    eraser.emit_clicked();
    press(&popover(&eraser), "整对象擦");
    assert!(matches!(
        window
            .engine_config()
            .read()
            .pens_config
            .eraser_config
            .style,
        EraserStyle::TrashCollidingStrokes
    ));

    more.emit_clicked();
    assert!(find_button(&popover(&more), "形状").is_none());
    press(&popover(&more), "文字");
    press(&popover(&more), "粗体");
    press(&popover(&more), "居中");
    {
        let shared = window.engine_config();
        let config = shared.read();
        let text = &config.pens_config.typewriter_config.text_style;
        assert_eq!(text.font_weight, 700);
        assert!(matches!(text.alignment, TextAlignment::Center));
    }
    press(&popover(&more), "表情符号");
    press(&popover(&more), "⭐");
    assert!(!window.active_tab_canvas().unwrap().empty());

    for (name, expected) in [
        ("激光笔", ToolStyle::Laser),
        ("平移", ToolStyle::OffsetCamera),
        ("缩放", ToolStyle::Zoom),
        ("纵向留白", ToolStyle::VerticalSpace),
    ] {
        more.emit_clicked();
        press(&popover(&more), "辅助");
        press(&popover(&more), name);
        assert_eq!(
            window.engine_config().read().pens_config.tools_config.style,
            expected
        );
    }
    more.emit_clicked();
    press(&popover(&more), "辅助");
    press(&popover(&more), "纵向留白");
    press(&popover(&more), "限定上下页边界");
    assert!(
        window
            .engine_config()
            .read()
            .pens_config
            .tools_config
            .verticalspace_tool_config
            .limit_movement_vertical_borders
    );
    more.emit_clicked();
    exercise_geometry(&window);
    exercise_paper(&window, &more);
    more.emit_clicked();
    exercise_component_preview(&window);
    exercise_single_board(&window);
    exercise_exit(&window);
    iterate();
}

#[track_caller]
fn wait_for<T>(mut probe: impl FnMut() -> Option<T>) -> T {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
    loop {
        iterate();
        if let Some(value) = probe() {
            return value;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "expected UI did not appear"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

fn exercise_toast_spacing(window: &RnAppWindow, preview: &str) {
    let overlay = window.overlays().toast_overlay();
    let toast = window.overlays().dispatch_toast_text(
        "未找到明确图形，已保留原笔迹",
        Some(std::time::Duration::from_secs(8)),
    );
    let card = wait_for(|| {
        widgets(&overlay).into_iter().find(|widget| {
            widget.css_name() == "toast" && widget.is_mapped() && widget.height() > 0
        })
    });
    // The native toast enters with a slide animation before settling.
    glib::MainContext::default()
        .block_on(glib::timeout_future(std::time::Duration::from_millis(400)));
    let dock = widgets(window)
        .into_iter()
        .find(|widget| widget.has_css_class("ola-dock"))
        .unwrap();
    let dock = dock.compute_bounds(window).unwrap();
    let card = card.compute_bounds(window).unwrap();
    let gap = dock.y() - card.y() - card.height();
    capture_preview(window, preview);
    assert!(
        gap >= 5.,
        "the toast must clear the tool dock by at least 5 logical pixels, measured {gap}"
    );
    toast.dismiss();
    iterate();
}

fn exercise_rotation_at_paper_edge(window: &RnAppWindow) {
    use rnote_compose::{penevent::PenEvent, style::smooth::SmoothOptions};
    use rnote_engine::strokes::{BrushStroke, Stroke};
    use std::time::Instant;

    let canvas = window.active_tab_canvas().unwrap();
    let line =
        PenPath::try_from_elements([150., 370.].map(|x| Element::new(Vector2::new(x, 62.), 1.)))
            .unwrap();
    let stroke = Stroke::BrushStroke(BrushStroke::from_penpath(
        line,
        Style::Smooth(SmoothOptions {
            stroke_width: 10.,
            ..Default::default()
        }),
    ));
    let flags = {
        let mut engine = canvas.engine_mut();
        engine.set_doc_layout(rnote_engine::document::Layout::FixedSize)
            | engine.import_generated_content(vec![(stroke, None)], false)
            | engine.camera_set_offset(Vector2::new(-48., -72.))
    };
    canvas.emit_handle_widget_flags(flags);
    let bounds = canvas
        .engine_ref()
        .extract_selection_content()
        .unwrap()
        .bounds()
        .unwrap();
    let center = bounds.center();
    let handle = Vector2::new(center.x, bounds.maxs.y + 28.);
    let rotated_handle = center - Vector2::new(handle.y - center.y, 0.);
    let outside_paper = center - Vector2::Y * 90.;
    let inside_paper = center + Vector2::Y * 90.;
    assert!(outside_paper.y < canvas.engine_ref().document.y);
    assert!(outside_paper.y > canvas.engine_ref().camera.viewport().mins.y + 4.);

    let paintable = gtk::WidgetPaintable::new(Some(window));
    let renderer = window.renderer().unwrap();
    let has_ink = |point: Vector2| {
        let screen = canvas
            .engine_ref()
            .camera
            .transform()
            .transform_point2(point);
        let sample = canvas
            .compute_point(
                window,
                &gtk::graphene::Point::new(screen.x as f32, screen.y as f32),
            )
            .unwrap();
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(
            &snapshot,
            f64::from(window.width()),
            f64::from(window.height()),
        );
        let rect = gtk::graphene::Rect::new(sample.x() - 4., sample.y() - 4., 8., 8.);
        let texture = renderer.render_texture(&snapshot.to_node().unwrap(), Some(&rect));
        let mut downloader = gtk::gdk::TextureDownloader::new(&texture);
        downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
        let (bytes, _) = downloader.download_bytes();
        bytes
            .as_ref()
            .chunks_exact(4)
            .any(|pixel| pixel[3] > 240 && pixel[..3].iter().all(|channel| *channel < 64))
    };
    let send = |event: PenEvent| {
        let (_, flags) = canvas
            .engine_mut()
            .handle_pen_event(event, None, Instant::now());
        canvas.emit_handle_widget_flags(flags);
    };
    wait_for(|| has_ink(center - Vector2::X * 90.).then_some(()));
    for point in [handle, rotated_handle] {
        send(PenEvent::Down {
            element: Element::new(point, 1.),
            modifier_keys: Default::default(),
        });
    }
    wait_for(|| has_ink(inside_paper).then_some(()));
    capture_preview(window, "native-classroom-rotation-drag.png");
    assert!(
        has_ink(outside_paper),
        "rotation clips visible ink above the paper edge"
    );

    send(PenEvent::Up {
        element: Element::new(rotated_handle, 0.),
        modifier_keys: Default::default(),
    });
    glib::MainContext::default()
        .block_on(glib::timeout_future(std::time::Duration::from_millis(200)));
    capture_preview(window, "native-classroom-rotation-released.png");
    assert!(
        has_ink(outside_paper),
        "repainting clips rotated ink above the paper edge"
    );
    canvas.set_unsaved_changes(false);
}

fn open_more(window: &RnAppWindow) -> gtk::Box {
    let more = named(window, "ola-more-trigger");
    more.emit_clicked();
    iterate();
    popover(&more)
}

fn exercise_document_menu(window: &RnAppWindow) {
    let menu = open_more(window);
    press(&menu, "板书文件");
    for required in ["新建板书", "打开板书…", "保存板书", "另存为…", "另存到云盘"]
    {
        assert!(
            find_button(&menu, required).is_some(),
            "missing document action {required}"
        );
    }
    assert!(
        find_button(&menu, "按宽度适应").is_none(),
        "view actions have their own group"
    );
    capture_preview(window, "native-classroom-document-menu.png");
    named(window, "ola-more-trigger").emit_clicked();
    iterate();
}

fn exercise_grouped_more(window: &RnAppWindow) {
    assert!(
        widgets(window)
            .into_iter()
            .all(|widget| widget.widget_name() != "ola-toolbox-handle"),
        "there must be no separate side menu"
    );
    let menu = open_more(window);
    let labels: Vec<_> = widgets(&menu)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
        .map(|label| label.label())
        .collect();
    for section in ["白板工具", "课堂资源", "文件与显示"] {
        assert!(
            labels.iter().any(|label| label == section),
            "missing group {section}"
        );
    }
    for entry in [
        "文字",
        "辅助",
        "底板设置",
        "课堂连接",
        "资料库",
        "组件库",
        "板书文件",
        "触屏与视图",
    ] {
        assert!(
            find_button(&menu, entry).is_some(),
            "{entry} belongs in More"
        );
    }
    assert!(find_button(&menu, "形状").is_none());
    capture_preview(window, "native-classroom-more-groups.png");
    press(&menu, "触屏与视图");
    assert!(find_button(&menu, "按宽度适应").is_some());
    let check_brush_size = |window: &RnAppWindow, normal_width| {
        let compact = widgets(window)
            .into_iter()
            .any(|widget| widget.has_css_class("ola-dock") && widget.has_css_class("compact"));
        let brush = window.overlays().penpicker().brush_toggle();
        let expected = if compact { 48 } else { normal_width };
        assert_eq!(brush.measure(gtk::Orientation::Horizontal, -1).0, expected);
    };
    check_brush_size(window, 56);
    press(&menu, "56 寸");
    check_brush_size(window, 64);
    capture_preview(window, "native-classroom-more-display.png");

    let app = window.app();
    window.close();
    iterate();
    let restored = RnAppWindow::new(app.upcast_ref());
    restored.init(true);
    restored.set_default_size(1250, 760);
    restored.present();
    iterate();
    assert!(
        restored
            .overlays()
            .toolbar_overlay()
            .has_css_class("ola-large-screen")
    );
    check_brush_size(&restored, 64);
    restored.close();
    iterate();
}

fn exercise_page_controls(window: &RnAppWindow) {
    use rnote_engine::{document::Layout, engine::EngineSnapshot};

    let canvas = window.active_tab_canvas().unwrap();
    let add = find_button(window, "添加一页").unwrap();
    let previous = find_button(window, "上一页").unwrap();
    let next = find_button(window, "下一页").unwrap();
    assert!(
        add.is_mapped(),
        "new infinite boards must show the page controls"
    );
    let number = widgets(window)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
        .find(|label| label.label() == "1 / 1")
        .unwrap();
    assert!(add.is_sensitive());
    assert!(!previous.is_sensitive() && !next.is_sensitive());

    let insert = |text: &str, y: f64| {
        window.set_pen_style(PenStyle::Brush);
        let flags = canvas
            .engine_mut()
            .insert_text(text.into(), Some(Vector2::new(80., y)));
        canvas.emit_handle_widget_flags(flags);
        iterate();
    };
    let height = canvas.engine_ref().document.config.format.height();
    let ink_y = height * 2.6;
    insert("第一页下方的板书", ink_y);
    let first_view = canvas.engine_ref().camera.offset();
    canvas.set_unsaved_changes(false);
    press(window, "添加一页");
    assert_eq!(
        number.label(),
        "1 / 2",
        "the plus button must add exactly one page and stay on the current page"
    );
    assert_eq!(canvas.engine_ref().camera.offset(), first_view);
    assert!(
        canvas.unsaved_changes(),
        "adding a blank page requires saving"
    );
    assert_eq!(canvas.engine_ref().document.config.layout, Layout::Infinite);
    press(window, "下一页");
    assert_eq!(number.label(), "2 / 2");
    let second_page = canvas.engine_ref().camera.viewport().mins.y;
    assert!(
        second_page > ink_y,
        "the appended page must open on blank paper"
    );
    insert("第二页", second_page + 100.);
    let second_view = canvas.engine_ref().camera.offset();
    press(window, "添加一页");
    assert_eq!(number.label(), "2 / 3");
    assert_eq!(canvas.engine_ref().camera.offset(), second_view);
    capture_preview(window, "native-classroom-pages.png");

    let context = glib::MainContext::default();
    let encoder = canvas.engine_ref().save_as_rnote_bytes("分页.olabn".into());
    let saved = context.block_on(encoder).unwrap().unwrap();
    let recovered = context
        .block_on(EngineSnapshot::load_from_rnote_bytes(saved))
        .unwrap();
    let flags = canvas.engine_mut().load_snapshot(recovered);
    canvas.emit_handle_widget_flags(flags);
    iterate();
    assert_eq!(
        number.label(),
        "2 / 3",
        "the blank last page survives saving without changing the current page"
    );
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        2
    );

    press(window, "上一页");
    assert_eq!(number.label(), "1 / 3");
    assert!(!previous.is_sensitive() && next.is_sensitive());
    press(window, "下一页");
    assert_eq!(number.label(), "2 / 3");

    let eraser = window.overlays().penpicker().eraser_toggle();
    eraser.emit_clicked();
    press(&popover(&eraser), "清屏");
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        1
    );
    window.overlays().penpicker().undo_button().emit_clicked();
    iterate();
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        2
    );
    canvas.set_unsaved_changes(false);
}

fn exercise_infinite_canvas(window: &RnAppWindow) {
    use rnote_compose::penevent::PenEvent;
    use rnote_engine::{document::Layout, engine::EngineSnapshot};
    use std::time::Instant;

    let canvas = window.active_tab_canvas().unwrap();
    assert_eq!(canvas.engine_ref().document.config.layout, Layout::Infinite);
    let original_format = canvas.engine_ref().document.config.format.size();
    for (index, direction) in [-Vector2::X, Vector2::X, -Vector2::Y, Vector2::Y]
        .into_iter()
        .enumerate()
    {
        let target = direction * original_format * 4.;
        // Use the same camera operation as the canvas scroll adjustments.
        for _ in 0..4 {
            let flags = canvas.engine_mut().camera_set_offset_expand(target);
            canvas.emit_handle_widget_flags(flags);
            iterate();
        }
        let center = canvas.engine_ref().camera.viewport_center();
        assert!(
            center.dot(direction) > original_format.dot(direction.abs()),
            "the viewport must travel beyond the original paper"
        );
        let end = center + Vector2::new(80., 45.);
        for event in [
            PenEvent::Down {
                element: Element::new(center, 1.),
                modifier_keys: Default::default(),
            },
            PenEvent::Down {
                element: Element::new(end, 1.),
                modifier_keys: Default::default(),
            },
            PenEvent::Up {
                element: Element::new(end, 1.),
                modifier_keys: Default::default(),
            },
        ] {
            let (_, flags) = canvas
                .engine_mut()
                .handle_pen_event(event, None, Instant::now());
            canvas.emit_handle_widget_flags(flags);
        }
        assert_eq!(
            canvas.engine_ref().take_snapshot().stroke_components.len(),
            index + 1
        );
    }
    let context = glib::MainContext::default();
    let encoder = canvas
        .engine_ref()
        .save_as_rnote_bytes("无限画布.rnote".into());
    let saved = context.block_on(encoder).unwrap().unwrap();
    let recovered = context
        .block_on(EngineSnapshot::load_from_rnote_bytes(saved))
        .unwrap();
    assert_eq!(recovered.document.config.layout, Layout::Infinite);
    assert_eq!(recovered.stroke_components.len(), 4);

    let picker = window.overlays().penpicker();
    let eraser = picker.eraser_toggle();
    eraser.emit_clicked();
    press(&popover(&eraser), "清屏");
    assert!(
        canvas
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .is_empty()
    );
    picker.undo_button().emit_clicked();
    iterate();
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        4
    );
    canvas.set_unsaved_changes(false);
}

fn exercise_startup(app: &RnApp) {
    app.activate();
    let window = wait_for(|| app.active_window().and_downcast::<RnAppWindow>());
    assert_default_fullscreen(&window);
    if let Some(path) = std::env::var_os("OLA_TEST_NATIVE_REOPEN_PATH") {
        let expected = gio::File::for_path(path);
        let restored = wait_for(|| {
            window.active_tab_canvas().filter(|canvas| {
                canvas
                    .output_file()
                    .is_some_and(|file| file.equal(&expected))
            })
        });
        assert!(
            !restored
                .engine_ref()
                .take_snapshot()
                .stroke_components
                .is_empty()
        );
        assert!(!restored.unsaved_changes());
    } else {
        // Run work queued by activation before checking that startup leaves the canvas empty.
        wait_for(|| {
            window
                .active_tab_canvas()
                .filter(|canvas| canvas.is_mapped())
        });
        glib::MainContext::default()
            .block_on(glib::timeout_future(std::time::Duration::from_millis(750)));
        let blank = window.active_tab_canvas().unwrap();
        assert!(
            blank
                .engine_ref()
                .take_snapshot()
                .stroke_components
                .is_empty(),
            "startup with isolated empty app data must open a blank whiteboard"
        );
        assert!(blank.empty());
        assert!(!blank.unsaved_changes());
        assert!(blank.output_file().is_none());
        assert_eq!(
            blank.engine_ref().camera.total_zoom(),
            rnote_engine::Camera::ZOOM_DEFAULT
        );
        capture_preview(&window, "native-classroom-blank-startup.png");
    }
    assert_eq!(window.n_tabs_open(), 1);
    window.close();
    iterate();
}

fn exercise_clear_page(window: &RnAppWindow) {
    let canvas = window.active_tab_canvas().unwrap();
    let flags = canvas
        .engine_mut()
        .set_doc_layout(rnote_engine::document::Layout::FixedSize);
    canvas.emit_handle_widget_flags(flags);
    let page_height = canvas.engine_ref().document.config.format.height();
    let flags = canvas.engine_mut().doc_add_page_fixed_size();
    canvas.emit_handle_widget_flags(flags);
    let background = canvas.engine_ref().document.config.background.clone();
    let insert = |text: &str, y: f64| {
        window.set_pen_style(PenStyle::Brush);
        let flags = canvas
            .engine_mut()
            .insert_text(text.into(), Some(Vector2::new(80., y)));
        canvas.emit_handle_widget_flags(flags);
    };
    insert("保留第一页", 100.);
    let keys = || {
        canvas
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .keys()
            .collect::<Vec<_>>()
    };
    let first_page = keys();
    insert("清除第二页", page_height + 80.);
    insert("本页也有多项", page_height + 160.);
    let both_pages = keys();
    assert_eq!(both_pages.len(), 3);
    let flags = canvas
        .engine_mut()
        .camera_set_offset(Vector2::new(0., page_height - 8.));
    canvas.emit_handle_widget_flags(flags);
    iterate();
    canvas.set_unsaved_changes(false);

    let picker = window.overlays().penpicker();
    let eraser = picker.eraser_toggle();
    eraser.emit_clicked();
    let popup = popover(&eraser);
    capture_preview(window, "native-classroom-clear-page.png");
    press(&popup, "清屏");
    assert_eq!(keys(), first_page);
    assert!(canvas.unsaved_changes());
    assert_eq!(canvas.engine_ref().document.height, 2. * page_height);
    assert_eq!(
        canvas.engine_ref().document.config.background.color,
        background.color
    );
    assert_eq!(
        canvas.engine_ref().document.config.background.pattern,
        background.pattern
    );

    eraser.emit_clicked();
    press(&popover(&eraser), "清屏");
    assert_eq!(keys(), first_page);
    picker.undo_button().emit_clicked();
    iterate();
    assert_eq!(keys(), both_pages);
    picker.redo_button().emit_clicked();
    iterate();
    assert_eq!(keys(), first_page);
    canvas.set_unsaved_changes(false);
}

fn exercise_fullscreen(window: &RnAppWindow) {
    let button = find_button(window, "进入全屏").expect("the fullscreen button must be named");
    let exit = named(window, "ola-exit-trigger");
    assert_eq!(
        button.next_sibling().as_ref(),
        Some(exit.upcast_ref::<gtk::Widget>()),
        "the fullscreen and restore toggle must sit immediately before Exit"
    );
    let surface = gtk::prelude::NativeExt::surface(window).unwrap();
    let original = (surface.width(), surface.height());
    let screen = surface
        .display()
        .monitor_at_surface(&surface)
        .unwrap()
        .geometry();
    button.emit_clicked();
    wait_for(|| (window.is_fullscreen() || window.is_maximized()).then_some(()));
    assert!(
        window.is_fullscreen(),
        "the dock button must cover the full screen"
    );
    wait_for(|| {
        ((surface.width() - screen.width()).abs() <= 1
            && (surface.height() - screen.height()).abs() <= 1)
            .then_some(())
    });
    assert!(has_accessible_label(&button, "退出全屏"));
    button.emit_clicked();
    wait_for(|| {
        (!window.is_fullscreen() && (surface.width(), surface.height()) == original).then_some(())
    });
    assert!(has_accessible_label(&button, "进入全屏"));
}

fn exercise_selection_cursor(window: &RnAppWindow) {
    let canvas = window.active_tab_canvas().unwrap();
    window.set_pen_style(PenStyle::Brush);
    iterate();
    let brush_cursor = canvas.cursor().unwrap();
    window.set_pen_style(PenStyle::Selector);
    iterate();
    let cursor = canvas.cursor().unwrap();
    let image_cursor = if cursor.texture().is_some() {
        cursor.clone()
    } else {
        cursor.fallback().unwrap()
    };
    assert_eq!(
        (image_cursor.hotspot_x(), image_cursor.hotspot_y()),
        (4, 4),
        "the selection cursor should point at the hit position with its arrow tip"
    );
    let texture = image_cursor.texture().unwrap();
    assert_eq!((texture.width(), texture.height()), (32, 32));
    let doubled = super::super::classroom_chrome::selection_cursor_texture(64).unwrap();
    assert_eq!((doubled.width(), doubled.height()), (64, 64));
    for (texture, scale) in [(&texture, 1), (&doubled, 2)] {
        let mut downloader = gtk::gdk::TextureDownloader::new(texture);
        downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
        let (pixels, stride) = downloader.download_bytes();
        let visible_rows = pixels
            .as_ref()
            .chunks_exact(stride)
            .filter(|row| {
                row[..texture.width() as usize * 4]
                    .chunks_exact(4)
                    .any(|pixel| pixel[3] > 200)
            })
            .count();
        assert!(
            visible_rows >= 22 * scale,
            "the arrow should fill most of its texture at {scale}×"
        );
    }
    canvas.enable_drawing_cursor(true);
    assert_eq!(canvas.cursor().as_ref(), Some(&cursor));
    canvas.enable_drawing_cursor(false);
    window.set_pen_style(PenStyle::Brush);
    iterate();
    assert_eq!(canvas.cursor().as_ref(), Some(&brush_cursor));
}

fn exercise_single_board(window: &RnAppWindow) {
    let context = glib::MainContext::default();
    let visible_dialog = || AdwApplicationWindowExt::visible_dialog(window);
    let root =
        std::env::var_os("BOARD_WORK").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let scratch = tempfile::tempdir_in(root).unwrap();
    let path = scratch.path().join("正在讲解.rnote");
    let original = gio::File::for_path(&path);
    let canvas = window.active_tab_canvas().unwrap();
    window.set_autosave(false);
    assert!(
        context
            .block_on(canvas.save_document_to_file(&original))
            .unwrap()
    );
    let original_bytes = std::fs::read(&path).unwrap();
    canvas.load_in_text("尚未保存的讲解".into(), None).unwrap();
    assert!(canvas.unsaved_changes());

    let incoming_path = scratch.path().join("下一课.olabn");
    let mut engine = rnote_engine::Engine::default();
    engine.document.config.background.pattern =
        rnote_engine::document::background::PatternStyle::Lines;
    let incoming_bytes =
        futures::executor::block_on(engine.save_as_rnote_bytes("下一课.olabn".into()))
            .unwrap()
            .unwrap();
    std::fs::write(&incoming_path, &incoming_bytes).unwrap();
    let incoming = gio::File::for_path(&incoming_path);
    let open = |file: &gio::File| {
        let window = window.clone();
        let file = file.clone();
        context.spawn_local(async move { window.open_file_w_dialogs(file, None, true).await })
    };

    let pending = open(&incoming);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(6);
    let dialog = loop {
        iterate();
        assert_eq!(
            window.n_tabs_open(),
            1,
            "opening a board must not create a second tab"
        );
        assert_eq!(window.active_tab_canvas().unwrap(), canvas);
        if let Some(dialog) = visible_dialog() {
            break dialog;
        }
        assert!(
            std::time::Instant::now() < until,
            "opening must ask before replacing unsaved work"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    };
    assert!(
        context.block_on(open(&incoming)).unwrap().is_none(),
        "another open request must not interrupt the pending prompt"
    );
    press(&dialog, "取消");
    assert!(context.block_on(pending).unwrap().is_none());
    assert_eq!(std::fs::read(&path).unwrap(), original_bytes);
    assert!(canvas.unsaved_changes());

    let broken = scratch.path().join("损坏的板书.rnote");
    std::fs::write(&broken, b"not an rnote file").unwrap();
    assert!(
        context
            .block_on(open(&gio::File::for_path(broken)))
            .unwrap()
            .is_none()
    );
    assert_eq!(window.active_tab_canvas().unwrap(), canvas);
    assert!(canvas.unsaved_changes());
    assert!(visible_dialog().is_none());

    let blocked = scratch.path().join("无法写入.rnote");
    std::fs::create_dir(&blocked).unwrap();
    canvas.set_output_file(Some(gio::File::for_path(&blocked)));
    let pending = open(&incoming);
    let dialog = wait_for(visible_dialog);
    press(&dialog, "保存并打开");
    assert!(context.block_on(pending).unwrap().is_none());
    assert!(blocked.is_dir());
    assert_eq!(window.active_tab_canvas().unwrap(), canvas);
    assert!(canvas.unsaved_changes());
    canvas.set_output_file(Some(original.clone()));

    let pending = open(&incoming);
    let dialog = wait_for(visible_dialog);
    capture_preview(window, "native-classroom-replace-board.png");
    press(&dialog, "保存并打开");
    assert!(context.block_on(pending).unwrap().is_some());
    assert_eq!(window.n_tabs_open(), 1);
    let new_board = window.active_tab_canvas().unwrap();
    assert!(new_board.output_file().unwrap().equal(&incoming));
    assert!(!new_board.unsaved_changes());
    assert_eq!(
        new_board.engine_ref().document.config.background.pattern,
        rnote_engine::document::background::PatternStyle::Lines
    );
    assert_eq!(std::fs::read(&incoming_path).unwrap(), incoming_bytes);
    assert_ne!(std::fs::read(&path).unwrap(), original_bytes);

    assert!(context.block_on(open(&original)).unwrap().is_some());
    assert!(
        visible_dialog().is_none(),
        "a saved board switches without asking"
    );
    assert_eq!(window.n_tabs_open(), 1);
    let current = window.active_tab_canvas().unwrap();
    assert!(current.output_file().unwrap().equal(&original));
    current
        .load_in_text("新建前的临时文字".into(), None)
        .unwrap();
    gio::prelude::ActionGroupExt::activate_action(window, "new-tab", None);
    let dialog = wait_for(visible_dialog);
    assert_eq!(dialog.title().as_str(), "新建板书");
    let saved = std::fs::read(&path).unwrap();
    press(&dialog, "不保存");
    let blank = wait_for(|| {
        window
            .active_tab_canvas()
            .filter(|canvas| canvas != &current)
    });
    assert!(blank.empty());
    assert_eq!(window.n_tabs_open(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    assert!(context.block_on(open(&original)).unwrap().is_some());
}

fn connection_panel(window: &RnAppWindow) -> Option<gtk::Box> {
    assert!(
        AdwApplicationWindowExt::visible_dialog(window).is_none(),
        "classroom connection belongs above More on the board"
    );
    widgets(window).into_iter().find_map(|widget| {
        (widget.has_css_class("ola-login-card") && widget.is_mapped() && widget.width() > 0)
            .then(|| widget.downcast::<gtk::Box>().unwrap())
    })
}

fn connection_qr(card: &gtk::Box) -> Option<gtk::Widget> {
    widgets(card).into_iter().find(|widget| {
        widget.has_css_class("ola-login-qr")
            && widget
                .first_child()
                .is_some_and(|image| image.is_mapped() && image.width() > 0)
    })
}

fn verify_compact_connection(window: &RnAppWindow, card: &gtk::Box, large: bool) {
    let bounds = card.compute_bounds(window).unwrap();
    let anchor = named(window, "ola-more-trigger")
        .compute_bounds(window)
        .unwrap();
    let gap = anchor.y() - bounds.bottom_right().y();
    assert!(
        (0. ..=20.).contains(&gap)
            && ((bounds.x() + bounds.width() * 0.5) - (anchor.x() + anchor.width() * 0.5)).abs()
                <= 20.,
        "classroom connection {bounds:?} must be anchored just above More {anchor:?}"
    );
    assert!(
        card.width() <= 330 && card.height() <= if large { 350 } else { 330 },
        "compact classroom connection is {}×{}",
        card.width(),
        card.height()
    );
    let close = find_button(card, "收起").unwrap();
    assert!(close.height() >= if large { 40 } else { 34 });
    assert!(find_button(card, "在授权页登录").is_none());
    println!("Classroom connection {}×{}", card.width(), card.height());
}

fn exercise_password_login(window: &RnAppWindow) {
    press(&open_more(window), "课堂连接");
    let card = wait_for(|| connection_panel(window).filter(|card| connection_qr(card).is_some()));
    let large = window
        .overlays()
        .toolbar_overlay()
        .has_css_class("ola-large-screen");
    verify_compact_connection(window, &card, large);
    let qr_height = card.height();
    press(&card, "用户名登录");
    let form = widgets(&card);
    let username = form
        .iter()
        .find_map(|w| w.downcast_ref::<gtk::Entry>())
        .unwrap();
    let password = form
        .iter()
        .find_map(|w| w.downcast_ref::<gtk::PasswordEntry>())
        .unwrap();
    let label = |text: &str| {
        widgets(&card)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
            .find(|label| label.label() == text && label.is_mapped())
    };
    for (text, field) in [
        ("用户名", username.upcast_ref::<gtk::Widget>()),
        ("密码", password.upcast_ref()),
    ] {
        let caption = label(text).expect("the login field must have a visible label");
        let bounds = caption.compute_bounds(&card).unwrap();
        assert!(bounds.bottom_right().y() < field.compute_bounds(&card).unwrap().y());
    }
    wait_for(|| (card.height() < qr_height).then_some(()));
    let scale = gtk::prelude::NativeExt::surface(window).unwrap().scale();
    capture_preview_at_scale(window, "mock-classroom-username.png", scale as f32);

    username.set_text("li");
    password.set_text("incorrect");
    press(&card, "登录");
    let platform = wait_for(|| {
        widgets(&card).into_iter().find_map(|widget| {
            widget
                .downcast::<gtk::DropDown>()
                .ok()
                .filter(|field| field.is_mapped())
        })
    });
    assert!(label("所属平台").is_some());
    platform.set_selected(1);
    press(&card, "登录");
    let denied = "账号、密码或授权无效，请重新确认";
    wait_for(|| label(denied).map(|_| ()));
    username.set_text("chen");
    password.set_text("fixture-only");
    iterate();
    assert!(label("所属平台").is_none());
    assert!(label(denied).is_none());
    password.emit_by_name::<()>("activate", &[]);
    wait_for(|| {
        widgets(&connection_panel(window)?)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
            .any(|label| label.label() == "陈老师" && label.is_mapped())
            .then_some(())
    });
}

fn measure_more(window: &RnAppWindow) -> (i32, i32) {
    let menu = open_more(window);
    let size = wait_for(|| {
        let library = find_button(&menu, "资料库")?;
        (library.is_mapped() && menu.width() > 0 && menu.height() > 0)
            .then(|| (menu.width(), menu.height()))
    });
    named(window, "ola-more-trigger").emit_clicked();
    iterate();
    size
}

fn verify_drive_layout(window: &RnAppWindow, more: (i32, i32), touch_height: f32) -> gtk::Box {
    let panel = wait_for(|| {
        widgets(window).into_iter().find_map(|widget| {
            (widget.has_css_class("ola-drive") && widget.is_mapped() && widget.width() > 0)
                .then(|| widget.downcast::<gtk::Box>().unwrap())
        })
    });
    let scroll = widgets(&panel)
        .into_iter()
        .find_map(|w| w.downcast::<gtk::ScrolledWindow>().ok())
        .unwrap();
    let adjustment = scroll.vadjustment();
    wait_for(|| (adjustment.upper() > adjustment.page_size() + 100.).then_some(()));
    let bounds = panel.compute_bounds(window).unwrap();
    let anchor = named(window, "ola-more-trigger")
        .compute_bounds(window)
        .unwrap();
    let bottom_gap = anchor.y() - (bounds.y() + bounds.height());
    assert!(
        (0. ..=20.).contains(&bottom_gap)
            && (bounds.x() + bounds.width() * 0.5 - (anchor.x() + anchor.width() * 0.5)).abs()
                <= 20.,
        "cloud drive {bounds:?} must be anchored just above More {anchor:?}"
    );
    assert!(
        panel.width() <= more.0 + 100 && panel.height() <= more.1 + 110,
        "cloud drive is {}×{} and More is {}×{}",
        panel.width(),
        panel.height(),
        more.0,
        more.1
    );
    assert_eq!(window.overlays().toast_overlay().margin_end(), 0);

    let save =
        ["另存到当前目录", "另存到默认目录"].map(|label| find_button(&panel, label).unwrap());
    let close = find_button(&panel, "收起").unwrap();
    let save_bounds = save
        .each_ref()
        .map(|button| button.compute_bounds(&panel).unwrap());
    let close_bounds = close.compute_bounds(&panel).unwrap();
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
    iterate();
    assert!(adjustment.value() > 0.);
    for (button, before) in save.iter().zip(save_bounds) {
        assert_eq!(button.compute_bounds(&panel).unwrap(), before);
        assert!(before.height() >= touch_height && before.y() + before.height() <= bounds.height());
    }
    assert_eq!(close.compute_bounds(&panel).unwrap(), close_bounds);
    assert!(close_bounds.height() >= touch_height && close_bounds.y() >= 0.);
    adjustment.set_value(0.);
    iterate();
    println!(
        "Drive {}×{}, More {}×{}, gap {bottom_gap}",
        panel.width(),
        panel.height(),
        more.0,
        more.1
    );
    panel
}

fn exercise_cloud_board(window: &RnAppWindow, more_size: (i32, i32)) {
    let visible_dialog = || AdwApplicationWindowExt::visible_dialog(window);
    window.set_autosave(false);
    let root =
        std::env::var_os("BOARD_WORK").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let scratch = tempfile::tempdir_in(root).unwrap();
    let path = scratch.path().join("正在讲解.rnote");
    let canvas = window.active_tab_canvas().unwrap();
    assert!(
        glib::MainContext::default()
            .block_on(canvas.save_document_to_file(&gio::File::for_path(&path)))
            .unwrap()
    );
    let original = std::fs::read(&path).unwrap();
    canvas.load_in_text("还在讲的内容".into(), None).unwrap();

    let scale = gtk::prelude::NativeExt::surface(window).unwrap().scale();
    let large_login = window
        .overlays()
        .toolbar_overlay()
        .has_css_class("ola-large-screen");
    if connection_panel(window).is_none() {
        // The signed-out cloud entry also opens classroom connection. Test that closing it
        // returns to the board and a fresh login stays above More.
        press(&open_more(window), "资料库");
        let first =
            wait_for(|| connection_panel(window).filter(|card| connection_qr(card).is_some()));
        press(&first, "收起");
        wait_for(|| connection_panel(window).is_none().then_some(()));

        press(&open_more(window), "课堂连接");
        let (card, tile) = wait_for(|| {
            let card = connection_panel(window)?;
            let tile = connection_qr(&card)?;
            Some((card, tile))
        });
        verify_compact_connection(window, &card, large_login);
        capture_preview_at_scale(window, "mock-classroom-qr.png", scale as f32);
        capture_native_region(
            window,
            "mock-classroom-qr-symbol.png",
            scale as f32,
            Some(&tile),
        );
    }
    let account = wait_for(|| {
        let card = connection_panel(window)?;
        find_button(&card, "打开我的云盘")?
            .is_mapped()
            .then_some(card)
    });
    press(&account, "打开我的云盘");
    let compact = verify_drive_layout(window, more_size, if large_login { 48. } else { 40. });
    let preview = if large_login {
        "native-cloud-panel-56.png"
    } else {
        "native-cloud-panel-43.png"
    };
    capture_preview_at_scale(window, preview, scale as f32);
    press(&compact, "收起");
    wait_for(|| (!compact.is_mapped()).then_some(()));

    let menu = open_more(window);
    wait_for(|| find_button(&menu, "资料库").filter(|button| button.is_mapped()));
    press(&menu, "触屏与视图");
    press(&menu, "56 寸");
    named(window, "ola-more-trigger").emit_clicked();
    let surface = gtk::prelude::NativeExt::surface(window).unwrap();
    let monitor = surface
        .display()
        .monitor_at_surface(&surface)
        .unwrap()
        .geometry();
    window.fullscreen();
    wait_for(|| {
        (window.is_fullscreen()
            && (surface.width() - monitor.width()).abs() <= 1
            && (surface.height() - monitor.height()).abs() <= 1)
            .then_some(())
    });
    let more_size = measure_more(window);
    press(&open_more(window), "资料库");
    let large = verify_drive_layout(window, more_size, 48.);
    capture_preview_at_scale(window, "native-cloud-panel-56.png", scale as f32);
    let menu = open_more(window);
    assert!(!large.is_mapped());
    wait_for(|| find_button(&menu, "资料库").filter(|button| button.is_mapped()));
    press(&menu, "资料库");
    verify_drive_layout(window, more_size, 48.);

    let drive_row = |title: &str| {
        wait_for(|| {
            widgets(window).into_iter().find(|widget| {
                widget.has_css_class("ola-drive-file")
                    && widgets(widget)
                        .into_iter()
                        .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
                        .any(|label| label.label() == title)
            })
        })
    };
    let row = drive_row("云盘三角形.rnote");
    press(&row, "打开");
    let confirm = wait_for(visible_dialog);
    assert_eq!(confirm.title().as_str(), "导入板书");
    assert_eq!(window.n_tabs_open(), 1);
    assert_eq!(window.active_tab_canvas().unwrap(), canvas);
    capture_preview_at_scale(window, "mock-classroom-import-prompt.png", scale as f32);
    press(&confirm, "取消");
    wait_for(|| row.is_sensitive().then_some(()));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(canvas.unsaved_changes());

    press(&row, "打开");
    press(&wait_for(visible_dialog), "保存并导入");
    let imported = wait_for(|| {
        window
            .active_tab_canvas()
            .filter(|canvas| canvas.doc_title_display() == "云盘三角形")
    });
    assert_eq!(window.n_tabs_open(), 1);
    assert!(imported.output_file().is_none());
    assert!(!imported.unsaved_changes());
    assert_ne!(std::fs::read(&path).unwrap(), original);

    window.overlays().toast_overlay().dismiss_all();
    let menu = open_more(window);
    press(&menu, "板书文件");
    press(&menu, "另存到云盘");
    let save = wait_for(|| visible_dialog().filter(|dialog| dialog.title() == "另存到云盘"));
    let name = widgets(&save)
        .into_iter()
        .find_map(|widget| widget.downcast::<gtk::Entry>().ok())
        .expect("the cloud copy can be named before saving");
    assert_eq!(name.text().as_str(), "云盘三角形");
    name.set_text("菜单另存测试");
    capture_preview(window, "mock-classroom-save-to-cloud.png");
    press(&save, "保存");
    let result = wait_for(|| {
        widgets(&window.overlays().toast_overlay())
            .into_iter()
            .find(|widget| widget.css_name() == "toast" && widget.is_mapped())
            .and_then(|toast| {
                widgets(&toast).into_iter().find_map(|widget| {
                    widget.downcast::<gtk::Label>().ok().and_then(|label| {
                        let title = label.label();
                        (label.is_mapped() && !title.is_empty() && title != "白板已登录")
                            .then_some(title)
                    })
                })
            })
    });
    assert_eq!(result.as_str(), "板书已另存到云盘");
    assert_eq!(window.active_tab_canvas().unwrap(), imported);
    assert!(imported.output_file().is_none());

    press(&open_more(window), "资料库");
    let drive = verify_drive_layout(window, more_size, 48.);
    press(&drive_row("备课资料"), "进入");
    wait_for(|| find_button(&drive, "上一级").filter(|button| button.is_sensitive()));
    for (button, name) in [
        ("另存到当前目录", "当前目录另存测试"),
        ("另存到默认目录", "默认目录另存测试"),
    ] {
        press(&drive, button);
        let dialog = wait_for(|| visible_dialog().filter(|dialog| dialog.title() == "另存到云盘"));
        let entry = widgets(&dialog)
            .into_iter()
            .find_map(|widget| widget.downcast::<gtk::Entry>().ok())
            .unwrap();
        entry.set_text(name);
        press(&dialog, "保存");
        wait_for(|| find_button(&drive, button).filter(|button| button.is_sensitive()));
    }
    drive_row("当前目录另存测试.olabn");
    press(&drive, "上一级");
    press(&drive_row("我的白板"), "进入");
    drive_row("默认目录另存测试.olabn");
    press(&drive_row("菜单另存测试.olabn"), "打开");
    let reopened = wait_for(|| {
        window
            .active_tab_canvas()
            .filter(|canvas| canvas.doc_title_display() == "菜单另存测试")
    });
    assert_eq!(window.n_tabs_open(), 1);
    assert_eq!(
        reopened
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .len(),
        imported
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .len()
    );
}

fn exercise_exit(window: &RnAppWindow) {
    use rnote_engine::engine::EngineSnapshot;

    let exit = named(window, "ola-exit-trigger");
    assert!(exit.child().unwrap().is::<gtk::Image>());
    let fullscreen = exit.prev_sibling().unwrap();
    assert!(has_accessible_label(&fullscreen, "进入全屏"));
    let divider = fullscreen.prev_sibling().unwrap();
    assert!(divider.is::<gtk::Separator>());
    let redo = window.overlays().penpicker().redo_button();
    assert_eq!(divider.prev_sibling().as_ref(), Some(redo.upcast_ref()));

    let canvas = window.active_tab_canvas().unwrap();
    let root =
        std::env::var_os("BOARD_WORK").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let scratch = tempfile::tempdir_in(root).unwrap();
    let path = scratch.path().join("讲义.rnote");
    let default_board =
        std::path::PathBuf::from(std::env::var_os("OLA_WHITEBOARD_DATA_DIR").unwrap())
            .join("default.olabn");
    let original = futures::executor::block_on(
        rnote_engine::Engine::default().save_as_rnote_bytes("讲义.rnote".into()),
    )
    .unwrap()
    .unwrap();
    std::fs::write(&path, &original).unwrap();
    let blank = glib::MainContext::default()
        .block_on(canvas.load_in_rnote_bytes(original.clone(), Some(&path)))
        .unwrap();
    canvas.emit_handle_widget_flags(blank);
    let insert = |canvas: &crate::RnCanvas, text: &str, y: f64| {
        let flags = {
            let mut engine = canvas.engine_mut();
            engine.change_pen_style(PenStyle::Brush)
                | engine.insert_text(text.into(), Some(Vector2::new(100., y)))
        };
        canvas.emit_handle_widget_flags(flags);
    };
    let read_stroke_count = || {
        let contents = std::fs::read(&default_board).ok()?;
        let snapshot =
            futures::executor::block_on(EngineSnapshot::load_from_rnote_bytes(contents)).unwrap();
        Some(snapshot.stroke_components.len())
    };
    insert(&canvas, "定时保存的内容", 120.);
    assert!(canvas.unsaved_changes());

    // An unusable destination must leave the edited board open for another attempt.
    window.set_autosave(false);
    std::fs::create_dir(&default_board).unwrap();
    exit.emit_clicked();
    wait_for(|| {
        assert!(adw::prelude::AdwApplicationWindowExt::visible_dialog(window).is_none());
        widgets(&window.overlays().toast_overlay())
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
            .find(|label| label.label() == "保存板书失败，请检查便携目录后重试")
    });
    assert!(window.is_visible() && canvas.unsaved_changes());
    std::fs::remove_dir(&default_board).unwrap();

    window.set_autosave_interval_secs(5);
    window.set_autosave(true);
    wait_for(|| (read_stroke_count() == Some(1)).then_some(()));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(
        canvas.output_file().unwrap().path().as_deref(),
        Some(path.as_path())
    );

    // A regular exit must include changes after the most recent timed save.
    window.set_autosave(false);
    insert(&canvas, "退出前的最后一笔", 240.);
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        2
    );
    let app = window.app();
    exit.emit_clicked();
    wait_for(|| {
        assert!(adw::prelude::AdwApplicationWindowExt::visible_dialog(window).is_none());
        (!window.is_visible()).then_some(())
    });
    assert_eq!(read_stroke_count(), Some(2));
    assert_eq!(std::fs::read(&path).unwrap(), original);

    app.activate();
    let reopened = wait_for(|| app.active_window().and_downcast::<RnAppWindow>());
    assert_default_fullscreen(&reopened);
    let restored = wait_for(|| {
        reopened.active_tab_canvas().filter(|canvas| {
            canvas.output_file().and_then(|file| file.path()).as_deref()
                == Some(default_board.as_path())
        })
    });
    assert_eq!(
        restored
            .engine_ref()
            .take_snapshot()
            .stroke_components
            .len(),
        2
    );
    assert!(!restored.unsaved_changes());

    glib::MainContext::default().block_on(async {
        reopened.set_autosave(false);
        insert(&restored, "写入中的快照", 360.);
        let mut saving = std::pin::pin!(restored.save_default_board());
        assert!(futures::poll!(saving.as_mut()).is_pending());
        insert(&restored, "写入期间新增的内容", 480.);
        reopened.close();
        assert!(!saving.await.unwrap());
        assert!(restored.unsaved_changes());
    });
    wait_for(|| (!reopened.is_visible()).then_some(()));
    assert_eq!(read_stroke_count(), Some(4));
}

fn assert_default_fullscreen(window: &RnAppWindow) {
    wait_for(|| window.is_fullscreen().then_some(()));
    let exit = named(window, "ola-exit-trigger");
    let restore = exit
        .prev_sibling()
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap();
    assert!(has_accessible_label(&restore, "退出全屏"));
    restore.emit_clicked();
    wait_for(|| (!window.is_fullscreen()).then_some(()));
}

fn exercise_paper(window: &RnAppWindow, more: &gtk::Button) {
    use rnote_engine::document::background::PatternStyle;

    let canvas = window.active_tab_canvas().unwrap();
    let previous = canvas.engine_ref().document.config.background;
    more.emit_clicked();
    press(&popover(more), "底板设置");
    press(&popover(more), "横线");
    capture_preview(window, "feedback-paper-native.png");
    assert_eq!(
        canvas.engine_ref().document.config.background.pattern,
        PatternStyle::Lines
    );
    assert_ne!(previous.pattern, PatternStyle::Lines);
    assert!(!window.split_view().shows_sidebar());
    gio::prelude::ActionGroupExt::activate_action(window, "open-settings", None);
    assert!(!window.split_view().shows_sidebar());
    assert!(popover(more).is_visible());
    press(&popover(more), "恢复欧拉底板");
    assert_eq!(
        canvas.engine_ref().document.config.background.pattern,
        PatternStyle::Dots
    );
}

fn verify_catalog_layout(window: &RnAppWindow, touch_height: f32) -> gtk::Box {
    let catalog = wait_for(|| {
        widgets(window).into_iter().find_map(|widget| {
            (widget.has_css_class("ola-catalog") && widget.is_mapped() && widget.width() > 0)
                .then(|| widget.downcast::<gtk::Box>().unwrap())
        })
    });
    let bounds = catalog.compute_bounds(window).unwrap();
    let anchor = named(window, "ola-more-trigger")
        .compute_bounds(window)
        .unwrap();
    let bottom_gap = anchor.y() - (bounds.y() + bounds.height());
    assert!(
        (0. ..=20.).contains(&bottom_gap)
            && (bounds.x() + bounds.width() * 0.5 - (anchor.x() + anchor.width() * 0.5)).abs()
                <= 20.
            && bounds.width() <= 390.
            && bounds.height() <= 436.,
        "compact catalog {bounds:?} must sit just above More {anchor:?}"
    );
    assert_eq!(window.overlays().toast_overlay().margin_end(), 0);
    let items = widgets(&catalog);
    let search = items
        .iter()
        .find_map(|w| w.downcast_ref::<gtk::SearchEntry>())
        .unwrap();
    let quick = items
        .iter()
        .find(|widget| widget.has_css_class("ola-catalog-quick"))
        .unwrap();
    let scroller = items
        .iter()
        .find_map(|w| w.downcast_ref::<gtk::ScrolledWindow>())
        .unwrap();
    let adjustment = scroller.vadjustment();
    wait_for(|| (adjustment.upper() > adjustment.page_size() + 80.).then_some(()));
    let search_before = search.compute_bounds(&catalog).unwrap();
    let quick_before = quick.compute_bounds(&catalog).unwrap();
    assert!(find_button(quick, "正方形").unwrap().height() as f32 >= touch_height);
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
    iterate();
    assert!(adjustment.value() > 0.);
    assert_eq!(search.compute_bounds(&catalog).unwrap(), search_before);
    assert_eq!(quick.compute_bounds(&catalog).unwrap(), quick_before);
    adjustment.set_value(0.);
    println!(
        "Catalog {}×{}, gap {bottom_gap}",
        catalog.width(),
        catalog.height()
    );
    catalog
}

fn exercise_component_preview(window: &RnAppWindow) {
    let canvas = window.active_tab_canvas().unwrap();
    let controllers = canvas.observe_controllers();
    let pointer = (0..controllers.n_items())
        .filter_map(|i| {
            controllers
                .item(i)?
                .downcast::<gtk::EventControllerMotion>()
                .ok()
        })
        .find(|c| c.name().as_deref() == Some("ola-component-pointer"))
        .expect("the board handles component hover");
    let preview = widgets(window)
        .into_iter()
        .find(|w| w.widget_name() == "ola-component-preview")
        .unwrap();
    press(&open_more(window), "组件库");
    let catalog = verify_catalog_layout(window, 40.);
    capture_preview(window, "native-compact-catalog-43.png");
    let search = widgets(&catalog)
        .into_iter()
        .find_map(|w| w.downcast::<gtk::SearchEntry>().ok())
        .unwrap();
    press(&catalog, "基础图形");
    search.set_text("漏斗");
    wait_for(|| {
        let funnel = find_button(&catalog, "漏斗")?;
        let line = find_button(&catalog, "直线")?;
        (funnel.is_mapped() && !line.is_mapped()).then_some(())
    });
    capture_preview(window, "native-funnel-catalog.png");

    // Exercise the native payload and canvas drop handler without depending on pointer timing.
    let funnel = find_button(&catalog, "漏斗").unwrap();
    let drag = funnel
        .observe_controllers()
        .snapshot()
        .into_iter()
        .find_map(|controller| controller.downcast::<gtk::DragSource>().ok())
        .unwrap();
    let drag_type = glib::Type::from_name("RnClassroomComponentDrag").unwrap();
    let target = controllers
        .snapshot()
        .into_iter()
        .filter_map(|controller| controller.downcast::<gtk::DropTarget>().ok())
        .find(|target| target.types().contains(&drag_type))
        .unwrap();
    let value = glib::value::BoxedValue(drag.content().unwrap().value(drag_type).unwrap());
    let stroke_count = canvas.engine_ref().take_snapshot().stroke_components.len();
    assert!(target.emit_by_name::<bool>("drop", &[&value, &180.0_f64, &125.0_f64]));
    assert_eq!(
        canvas.engine_ref().take_snapshot().stroke_components.len(),
        stroke_count + 1
    );
    let selected = canvas.engine_ref().extract_selection_content().unwrap();
    let [stroke] = selected.strokes.as_slice() else {
        panic!("the funnel should be one editable stroke");
    };
    assert!(matches!(
        stroke.stroke.as_ref(),
        rnote_engine::strokes::Stroke::ShapeStroke(shape)
            if matches!(&shape.shape, rnote_compose::shapes::Shape::Polygon(p) if p.path.len() == 3)
    ));
    assert!(!catalog.is_mapped());

    press(&open_more(window), "组件库");
    let catalog = wait_for(|| {
        widgets(window)
            .into_iter()
            .find(|widget| widget.has_css_class("ola-catalog") && widget.is_mapped())
    });
    let quick = widgets(&catalog)
        .into_iter()
        .find(|widget| widget.has_css_class("ola-catalog-quick"))
        .unwrap();
    press(&quick, "正方形");
    assert!(!catalog.is_mapped());
    let move_to = |x: f64, y: f64| {
        pointer.emit_by_name::<()>("motion", &[&x, &y]);
        std::thread::sleep(std::time::Duration::from_millis(25));
        iterate();
        preview.compute_bounds(window).unwrap()
    };
    let first = move_to(180., 125.);
    assert!(preview.is_visible() && first.width() > 70.);
    let second = move_to(244., 171.);
    assert!((second.x() - first.x() - 64.).abs() < 2.);
    assert!((second.y() - first.y() - 46.).abs() < 2.);
    pointer.emit_by_name::<()>("leave", &[]);
    assert!(!preview.is_visible());
    let _ = move_to(244., 171.);
    press(window, "取消");
    let _ = move_to(180., 125.);
    assert!(!preview.is_visible());
}

fn exercise_geometry(window: &RnAppWindow) {
    use p2d::math::Vector2;
    use rnote_compose::{
        Style,
        penevent::PenEvent,
        penpath::{Element, PenPath},
    };
    use rnote_engine::{
        engine::{LayeredStroke, StrokeContent},
        strokes::{BrushStroke, Stroke, resize::ImageSizeOption},
    };
    use std::{sync::Arc, time::Instant};

    let canvas = window.active_tab_canvas().unwrap();
    let center = canvas.engine_ref().camera.viewport().center();
    let path = PenPath::try_from_elements((0..=128).map(|n| {
        let (sin, cos) = (TAU * f64::from(n) / 128.).sin_cos();
        let (tilt_sin, tilt_cos) = 0.28_f64.sin_cos();
        Element::new(
            Vector2::new(
                100. * cos * tilt_cos - 89. * sin * tilt_sin,
                100. * cos * tilt_sin + 89. * sin * tilt_cos,
            ),
            0.6,
        )
    }))
    .unwrap();
    let content = StrokeContent::default().with_strokes(vec![LayeredStroke {
        stroke: Arc::new(Stroke::BrushStroke(BrushStroke::from_penpath(
            path,
            Style::default(),
        ))),
        layer: Default::default(),
    }]);
    let flags = canvas.engine_mut().insert_stroke_content(
        content,
        center - Vector2::splat(100.),
        ImageSizeOption::RespectOriginalSize,
    );
    canvas.emit_handle_widget_flags(flags);
    let picker = window.overlays().penpicker();
    let before = window
        .engine_config()
        .read()
        .pens_config
        .selector_config
        .style;
    let fit = picker.geometry_button();
    fit.emit_clicked();
    iterate();
    assert!(fit.has_css_class("suggested-action"));
    assert!(picker.selector_toggle().has_css_class("ola-fitting"));
    assert_eq!(
        canvas.cursor().unwrap().name().as_deref(),
        Some("crosshair")
    );

    let frame = || {
        let start = center - Vector2::splat(130.);
        let end = center + Vector2::splat(130.);
        for event in [
            PenEvent::Down {
                element: Element::new(start, 1.),
                modifier_keys: Default::default(),
            },
            PenEvent::Down {
                element: Element::new(end, 1.),
                modifier_keys: Default::default(),
            },
            PenEvent::Up {
                element: Element::new(end, 0.),
                modifier_keys: Default::default(),
            },
        ] {
            let (_, flags) = canvas.engine_mut().handle_pen_event(
                event,
                Some(rnote_engine::pens::PenMode::Pen),
                Instant::now(),
            );
            canvas.emit_handle_widget_flags(flags);
        }
        iterate();
    };
    let sheet = super::super::classroom::chrome(window)
        .unwrap()
        .candidates();
    frame();
    assert!(sheet.is_visible(), "ambiguous ink opens a floating list");
    assert!(canvas.engine_ref().nothing_selected());
    assert!(
        widgets(sheet)
            .into_iter()
            .any(|w| w.has_css_class("ola-choice-primary"))
    );
    press(sheet, "保留原样");
    assert!(!sheet.is_visible());
    assert!(fit.has_css_class("suggested-action"));

    frame();
    press(sheet, "圆");
    assert!(!sheet.is_visible());
    assert!(!fit.has_css_class("suggested-action"));
    assert!(!picker.selector_toggle().has_css_class("ola-fitting"));
    assert!(picker.selector_toggle().is_active());
    assert!(!canvas.engine_ref().nothing_selected());
    assert_eq!(
        window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .style,
        before,
        "the last regular selection mode resumes after fitting"
    );
}
