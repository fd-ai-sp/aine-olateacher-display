use super::*;
use crate::RnApp;
use gtk4::gio;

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

fn press(root: &impl IsA<gtk::Widget>, label: &str) {
    let button = widgets(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| {
            button.label().as_deref() == Some(label)
                || button.tooltip_text().as_deref() == Some(label)
                || button.child().is_some_and(|child| {
                    widgets(&child).into_iter().any(|child| {
                        child
                            .downcast::<gtk::Label>()
                            .is_ok_and(|value| value.label() == label)
                    })
                })
        })
        .unwrap_or_else(|| panic!("missing enabled tool option {label}"));
    assert!(button.is_sensitive(), "{label} must be enabled");
    button.emit_clicked();
    iterate();
}

fn choose(root: &gtk::Box, name: &str, index: u32) {
    let item = widgets(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::DropDown>().ok())
        .find(|field| field.tooltip_text().as_deref() == Some(name))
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

#[test]
fn native_dock_popups_open_switch_and_apply_tool_settings() {
    gtk::init().unwrap();
    adw::init().unwrap();
    crate::setup_gresources().unwrap();
    let app = RnApp::new();
    app.register(gio::Cancellable::NONE).unwrap();
    let window = RnAppWindow::new(app.upcast_ref());
    window.init(true);
    window.set_default_size(1250, 760);
    window.present();
    iterate();

    let picker = window.overlays().penpicker();
    let select = picker.selector_toggle();
    let brush = picker.brush_toggle();
    let eraser = picker.eraser_toggle();
    let ink = named(&window, "ola-ink-trigger");
    let more = named(&window, "ola-more-trigger");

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
    press(&popover(&more), "形状");
    press(&popover(&more), "样式");
    choose(&popover(&more), "笔触", 1);
    press(&popover(&more), "填充");
    choose(&popover(&more), "填充样式", 2);
    press(&popover(&more), "样式");
    press(&popover(&more), "曲线");
    press(&popover(&more), "多边形");
    assert!(matches!(
        window
            .engine_config()
            .read()
            .pens_config
            .shaper_config
            .builder_type,
        ShapeBuilderType::Polygon
    ));

    more.emit_clicked();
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
    window.destroy();
    iterate();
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
            let (_, flags) = canvas
                .engine_mut()
                .handle_pen_event(event, None, Instant::now());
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
