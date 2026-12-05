use super::classroom_chrome::{Chrome, icon};
use super::classroom_exit::{self, BoardChange};
use super::classroom_tools::ResourcePanel;
use crate::{RnAppWindow, RnCanvas, RnCanvasWrapper};
use adw::{prelude::*, subclass::prelude::ObjectSubclassIsExt};
use gtk4::{self as gtk, gdk, glib};
use p2d::{bounding_volume::BoundingVolume, math::Vector2};
use rnote_compose::{
    Color,
    style::{Composer, smooth::SmoothOptions},
};
use rnote_engine::{
    Engine, WidgetFlags,
    classroom_document::{classroom_component_shapes, classroom_paper},
    document::{DocumentConfig, Layout, background::Background},
    pens::selector::geometry_fit::{Figure, school},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

thread_local! {
    static STYLE: std::cell::OnceCell<()> = const { std::cell::OnceCell::new() };
}

type CatalogEntry = (&'static str, &'static str, &'static str);

#[derive(Clone, Debug, glib::Boxed)]
#[boxed_type(name = "RnClassroomComponentDrag")]
struct ComponentDrag(&'static str);

const BASIC: &[CatalogEntry] = &[
    ("line", "直线", "线段"),
    ("arrow", "箭头", "箭头"),
    ("rect", "矩形", "长方形"),
    ("ellipse", "椭圆", "圆"),
    ("polyline", "折线", "折线"),
    ("polygon", "多边形", "多边形"),
    ("funnel", "漏斗", "交叉 沙漏 funnel"),
];
const CURVES: &[CatalogEntry] = &[
    ("foci_ellipse", "焦点椭圆", "焦点"),
    ("quadbez", "二次贝塞尔", "曲线 二次"),
    ("cubbez", "三次贝塞尔", "曲线 三次"),
];
const AXES: &[CatalogEntry] = &[
    ("grid", "网格", "网格"),
    ("coord_system_2d", "二维坐标系", "平面 坐标轴"),
    ("quadrant_coord_system_2d", "单象限坐标系", "象限 坐标轴"),
    ("coord_system_3d", "三维坐标系", "立体 空间 坐标轴"),
];
const PRESETS: &[CatalogEntry] = &[
    ("triangle", "三角形", "三边"),
    ("circle", "圆", "圆形"),
    ("square", "正方形", "方形"),
];

pub(super) fn init(window: &RnAppWindow) {
    STYLE.with(|style| {
        style.get_or_init(|| {
            let provider = gtk::CssProvider::new();
            provider.load_from_string(include_str!("../../data/classroom/native.css"));
            gtk::style_context_add_provider_for_display(
                &gtk::prelude::WidgetExt::display(window),
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        });
    });
    window.add_css_class("ola-editor");
    let _ = window.imp().classroom.set(Chrome::new(window));

    let escape = gtk::EventControllerKey::new();
    escape.set_propagation_phase(gtk::PropagationPhase::Capture);
    escape.connect_key_pressed(glib::clone!(
        #[weak]
        window,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(chrome) = chrome(&window)
            {
                return chrome.cancel_choices();
            }
            glib::Propagation::Proceed
        }
    ));
    window.add_controller(escape);

    window
        .overlays()
        .tabview()
        .connect_selected_page_notify(glib::clone!(
            #[weak]
            window,
            move |_| {
                if let Some(chrome) = chrome(&window) {
                    chrome.clear_candidates();
                    if let Some(canvas) = window.active_tab_canvas() {
                        chrome.refresh_board_controls(&canvas);
                    }
                }
            }
        ));
}

pub(super) fn chrome(window: &RnAppWindow) -> Option<&Chrome> {
    window.imp().classroom.get()
}

/// Stage the next board before asking about edits. Close the outgoing page only at commit.
pub(super) async fn replace_board(
    window: &RnAppWindow,
    change: BoardChange,
    load: impl AsyncFnOnce(&RnCanvas) -> anyhow::Result<Option<WidgetFlags>>,
) -> anyhow::Result<Option<RnCanvasWrapper>> {
    let state = window.imp();
    if state.close_in_progress.get() || state.board_switch_in_progress.replace(true) {
        return Ok(None);
    }

    let result = async {
        let wrapper = window.new_canvas_wrapper();
        let canvas = wrapper.canvas();
        let Some(flags) = load(&canvas).await? else {
            return Ok(None);
        };

        if let Some(page) = window.active_tab_page() {
            let outgoing = page.child().downcast::<RnCanvasWrapper>().unwrap().canvas();
            // Let an already-started save settle before deciding whether to prompt.
            while outgoing.save_in_progress() {
                glib::timeout_future(Duration::from_millis(40)).await;
            }
            if outgoing.unsaved_changes()
                && !classroom_exit::confirm_save(window, &[outgoing], change).await
            {
                return Ok(None);
            }
            state.closing_board_for_replacement.set(true);
            window.close_tab_request(&page);
        }
        window.append_wrapper_new_tab(&wrapper);
        window.handle_widget_flags(flags, &canvas);
        Ok(Some(wrapper))
    }
    .await;
    state.board_switch_in_progress.set(false);
    result
}

pub(super) fn setup_document_defaults(window: &RnAppWindow) {
    let default = DocumentConfig::default();
    let mut preset = window.document_config_preset_mut();
    // New classroom boards are infinite. Opening a saved board loads its own layout.
    preset.layout = Layout::Infinite;
    if preset.format.size() == default.format.size()
        && preset.background.color == default.background.color
        && preset.background.pattern == default.background.pattern
        && preset.background.pattern_color == default.background.pattern_color
        && preset.background.pattern_size == default.background.pattern_size
    {
        preset.format.set_width(1200.);
        preset.format.set_height(560.);
        preset.format.show_borders = false;
        preset.format.show_origin_indicator = false;
        preset.background = classroom_paper();
    }
}

pub(super) fn apply_paper(window: &RnAppWindow) {
    change_paper(window, |background| *background = classroom_paper());
}

pub(super) fn use_infinite_canvas(window: &RnAppWindow) {
    let Some(canvas) = window.active_tab_canvas() else {
        return;
    };
    let mut flags = canvas.engine_mut().set_doc_layout(Layout::Infinite);
    flags.store_modified = true;
    flags.refresh_ui = true;
    canvas.emit_handle_widget_flags(flags);
}

pub(super) fn change_paper(window: &RnAppWindow, change: impl FnOnce(&mut Background)) {
    let Some(canvas) = window.active_tab_canvas() else {
        return;
    };
    let flags = {
        let mut engine = canvas.engine_mut();
        change(&mut engine.document.config.background);
        let mut flags = engine.background_rendering_regenerate();
        flags.store_modified = true;
        flags.refresh_ui = true;
        flags
    };
    canvas.emit_handle_widget_flags(flags);
}

pub(super) fn setup_canvas(window: &RnAppWindow, canvas: &RnCanvas) {
    canvas.add_css_class("ola-board-view");
    let flags = {
        let mut engine = canvas.engine_mut();
        engine.doc_resize_to_fit_content() | engine.background_rendering_regenerate()
    };
    canvas.emit_handle_widget_flags(flags);

    let pointer = gtk::EventControllerMotion::new();
    pointer.set_name(Some("ola-component-pointer"));
    pointer.set_propagation_phase(gtk::PropagationPhase::Capture);
    let move_preview = glib::clone!(
        #[weak]
        window,
        #[weak]
        canvas,
        move |_: &gtk::EventControllerMotion, x: f64, y: f64| {
            if let Some(chrome) = chrome(&window) {
                chrome.update_placement_preview(&canvas, x, y);
            }
        }
    );
    pointer.connect_enter(move_preview.clone());
    pointer.connect_motion(move_preview);
    pointer.connect_leave(glib::clone!(
        #[weak]
        window,
        move |_| if let Some(chrome) = chrome(&window) {
            chrome.hide_placement_preview();
        }
    ));
    canvas.add_controller(pointer);

    let placement = gtk::GestureClick::new();
    placement.set_button(gdk::BUTTON_PRIMARY);
    placement.set_propagation_phase(gtk::PropagationPhase::Capture);
    placement.connect_pressed(glib::clone!(
        #[weak]
        window,
        #[weak]
        canvas,
        move |gesture, _, x, y| {
            let Some(chrome) = chrome(&window) else {
                return;
            };
            let pending = chrome.take_placement();
            chrome.clear_candidates();
            if let Some(strokes) = pending {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                place_component(&window, &canvas, x, y, move |engine, pos| {
                    Ok(engine.insert_prepared_classroom_component(strokes, pos))
                });
            }
        }
    ));
    canvas.add_controller(placement);

    // The catalog and canvas share a private GValue type. Ordinary text and
    // file drops still go through Rnote's existing handlers.
    let catalog_drop = gtk::DropTarget::new(ComponentDrag::static_type(), gdk::DragAction::COPY);
    catalog_drop.connect_drop(glib::clone!(
        #[weak]
        window,
        #[weak]
        canvas,
        #[upgrade_or]
        false,
        move |_, value, x, y| {
            let Ok(component) = value.get::<ComponentDrag>() else {
                return false;
            };
            place_component(&window, &canvas, x, y, |engine, pos| {
                engine.insert_classroom_component(component.0, pos, component_width(engine))
            });
            if let Some(chrome) = chrome(&window) {
                chrome.close_resource(ResourcePanel::Catalog);
            }
            true
        }
    ));
    canvas.add_controller(catalog_drop);
}

pub(super) fn component_width(engine: &Engine) -> f64 {
    160. / engine.camera.total_zoom().max(0.2)
}

fn place_component(
    window: &RnAppWindow,
    canvas: &RnCanvas,
    x: f64,
    y: f64,
    insert: impl FnOnce(&mut Engine, Vector2) -> anyhow::Result<WidgetFlags>,
) {
    let result = {
        let mut engine = canvas.engine_mut();
        let pos = engine
            .camera
            .transform()
            .inverse()
            .transform_point2(Vector2::new(x, y));
        insert(&mut engine, pos)
    };
    match result {
        Ok(flags) => {
            // Native selection provides movement, resizing and adjustment handles.
            window.set_pen_style(rnote_engine::pens::PenStyle::Selector);
            canvas.emit_handle_widget_flags(flags);
            canvas.grab_focus();
        }
        Err(error) => {
            window.overlays().dispatch_toast_error(&error.to_string());
        }
    }
}

pub(super) fn drawer_heading(
    window: &RnAppWindow,
    title: &str,
    subtitle: Option<&str>,
) -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    header.add_css_class("ola-drawer-heading");
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
    labels.set_hexpand(true);
    let heading = gtk::Label::new(Some(title));
    heading.set_xalign(0.);
    heading.add_css_class("ola-panel-title");
    labels.append(&heading);
    if let Some(subtitle) = subtitle {
        let description = gtk::Label::new(Some(subtitle));
        description.set_xalign(0.);
        description.set_wrap(true);
        description.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        description.set_max_width_chars(22);
        description.set_ellipsize(gtk::pango::EllipsizeMode::End);
        description.set_lines(2);
        description.set_tooltip_text(Some(subtitle));
        description.add_css_class("ola-muted");
        labels.append(&description);
    }
    header.append(&labels);

    let close = gtk::Button::new();
    close.set_child(Some(&icon("x", 19)));
    close.set_tooltip_text(Some("收起"));
    close.update_property(&[gtk::accessible::Property::Label("收起")]);
    close.add_css_class("ola-icon-button");
    close.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| {
            if let Some(chrome) = chrome(&window) {
                chrome.close();
            }
        }
    ));
    header.append(&close);
    header
}

pub(super) fn show_catalog(window: &RnAppWindow) {
    let Some(chrome) = chrome(window) else { return };
    if window.active_tab_canvas().is_none() {
        window.overlays().dispatch_toast_error("请先打开或新建板书");
        return;
    }

    let body = gtk::Box::new(gtk::Orientation::Vertical, 5);
    body.add_css_class("ola-catalog");
    body.add_css_class("ola-popup-card");
    let heading = drawer_heading(window, "组件库", Some("点选图形放置，或直接拖入画布"));
    let emblem = icon("components", 23);
    emblem.add_css_class("ola-catalog-emblem");
    heading.prepend(&emblem);
    body.append(&heading);

    let search = gtk::SearchEntry::builder()
        .placeholder_text("搜索图形、曲线或坐标系")
        .build();
    search.add_css_class("ola-catalog-search");
    body.append(&search);
    let groups = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    groups.set_homogeneous(true);
    groups.add_css_class("ola-catalog-tabs");
    body.append(&groups);

    let diagram_list = gtk::Box::new(gtk::Orientation::Vertical, 7);
    diagram_list.add_css_class("ola-catalog-list");
    let mut sections = Vec::new();
    let school: Vec<_> = school::CATALOG
        .iter()
        .filter(|template| {
            !BASIC
                .iter()
                .chain(CURVES)
                .chain(AXES)
                .chain(PRESETS)
                .any(|item| item.0 == template.key)
        })
        .map(|template| (template.key, template.name, template.terms))
        .collect();
    for (title, tone, items, columns) in [
        ("基础图形", "basic", BASIC, 3),
        ("曲线构造", "curves", CURVES, 3),
        ("坐标网格", "axes", AXES, 2),
        ("教学图形", "basic", school.as_slice(), 3),
    ] {
        let section = gtk::Box::new(gtk::Orientation::Vertical, 4);
        section.add_css_class("ola-catalog-section");
        section.add_css_class(tone);
        let heading = gtk::Label::new(Some(title));
        heading.set_xalign(0.);
        heading.add_css_class("ola-catalog-section-title");
        section.append(&heading);

        let grid = gtk::FlowBox::new();
        grid.set_min_children_per_line(columns);
        grid.set_max_children_per_line(columns);
        grid.set_homogeneous(true);
        grid.set_row_spacing(6);
        grid.set_column_spacing(6);
        grid.set_selection_mode(gtk::SelectionMode::None);
        let mut cards = Vec::new();
        for &entry in items {
            let card = component_button(window, entry, tone, false);
            let row = gtk::FlowBoxChild::new();
            row.set_child(Some(&card));
            grid.insert(&row, -1);
            cards.push((
                row,
                format!("{} {} {}", entry.0, entry.1, entry.2).to_lowercase(),
            ));
        }
        section.append(&grid);
        diagram_list.append(&section);
        sections.push((section, cards));
    }
    let scroller = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .overlay_scrolling(false)
        .propagate_natural_height(true)
        .min_content_height(76)
        .max_content_height(164)
        .child(&diagram_list)
        .build();
    body.append(&scroller);
    let sections = Rc::new(sections);
    let selected = Rc::new(std::cell::Cell::new(0));
    let mut first: Option<gtk::ToggleButton> = None;
    for (index, title) in ["全部", "基础图形", "曲线构造", "坐标网格", "教学图形"]
        .into_iter()
        .enumerate()
    {
        let tab = gtk::ToggleButton::with_label(title);
        tab.add_css_class("flat");
        if let Some(first) = first.as_ref() {
            tab.set_group(Some(first));
        } else {
            tab.set_active(true);
            first = Some(tab.clone());
        }
        tab.connect_toggled(glib::clone!(
            #[weak]
            search,
            #[weak]
            scroller,
            #[strong]
            sections,
            #[strong]
            selected,
            move |tab| {
                if tab.is_active() {
                    selected.set(index);
                    refresh_catalog(&sections, index, &search.text());
                    scroller.vadjustment().set_value(0.);
                }
            }
        ));
        groups.append(&tab);
    }
    search.connect_search_changed(glib::clone!(
        #[weak]
        scroller,
        move |entry| {
            refresh_catalog(&sections, selected.get(), &entry.text());
            scroller.vadjustment().set_value(0.);
        }
    ));

    let quick = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    quick.add_css_class("ola-catalog-quick");
    quick.append(&gtk::Label::new(Some("教学预设")));
    for &entry in PRESETS {
        quick.append(&component_button(window, entry, "basic", true));
    }
    body.append(&quick);

    chrome.open_resource(ResourcePanel::Catalog, &body);
}

type CatalogSection = (gtk::Box, Vec<(gtk::FlowBoxChild, String)>);

fn refresh_catalog(sections: &[CatalogSection], active: usize, query: &str) {
    let query = query.trim().to_lowercase();
    for (index, (section, rows)) in sections.iter().enumerate() {
        let mut any = false;
        for (row, text) in rows {
            let visible = text.contains(&query);
            row.set_visible(visible);
            any |= visible;
        }
        section.set_visible(any && (active == 0 || active == index + 1));
    }
}

fn component_button(
    window: &RnAppWindow,
    entry: CatalogEntry,
    tone: &str,
    quick: bool,
) -> gtk::Button {
    let (key, name, _) = entry;
    let button = gtk::Button::new();
    button.set_tooltip_text(Some(name));
    let orientation = if quick {
        gtk::Orientation::Horizontal
    } else {
        gtk::Orientation::Vertical
    };
    let content = gtk::Box::new(orientation, 3);
    content.set_valign(gtk::Align::Center);
    content.set_halign(gtk::Align::Center);
    let drawing = gtk::DrawingArea::new();
    drawing.set_content_width(if quick { 19 } else { 63 });
    drawing.set_content_height(if quick { 16 } else { 30 });
    let width = if quick { 15. } else { 40. };
    let shapes = classroom_component_shapes(key, Vector2::ZERO, width).unwrap_or_default();
    let color = match tone {
        "curves" => Color::new(0.48, 0.33, 0.17, 1.),
        "axes" => Color::new(0.25, 0.37, 0.52, 1.),
        _ => Color::new(0.14, 0.42, 0.32, 1.),
    };
    let draw_style = SmoothOptions {
        stroke_color: Some(color),
        stroke_width: if quick { 1.0 } else { 1.55 },
        ..Default::default()
    };
    let ink_span = shapes
        .iter()
        .map(|shape| shape.composed_bounds(&draw_style))
        .reduce(|a, b| a.merged(&b))
        .map(|bounds| 2. * bounds.mins.abs().max(bounds.maxs.abs()));
    drawing.set_draw_func(move |_, cx, width, height| {
        let _ = cx.save();
        let size = Vector2::new(f64::from(width), f64::from(height));
        cx.translate(size.x * 0.5, size.y * 0.5);
        // Keep both rims and other tall outlines inside the fixed preview area.
        if let Some(ink_span) = ink_span {
            let available = size - Vector2::splat(2.);
            let scale = (available / ink_span.max(Vector2::ONE))
                .min_element()
                .clamp(f64::EPSILON, 1.);
            cx.scale(scale, scale);
        }
        let mut native = piet_cairo::CairoRenderContext::new(cx);
        for shape in &shapes {
            shape.draw_composed(&mut native, &draw_style);
        }
        let _ = cx.restore();
    });
    content.append(&drawing);
    content.append(&gtk::Label::new(Some(name)));
    button.set_child(Some(&content));
    button.add_css_class(if quick {
        "ola-quick-figure"
    } else {
        "ola-component-card"
    });
    button.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| if let Some(chrome) = chrome(&window) {
            chrome.close();
            chrome.start_placement(&window, key, name);
        }
    ));
    let source = gtk::DragSource::new();
    source.set_actions(gdk::DragAction::COPY);
    source.set_content(Some(&gdk::ContentProvider::for_value(
        &ComponentDrag(key).to_value(),
    )));
    button.add_controller(source);
    button
}

fn figure_name(figure: &Figure) -> &str {
    match figure {
        Figure::Line(_) => "线段",
        Figure::Triangle(_) => "三角形",
        Figure::Rectangle(_) => "矩形",
        Figure::Oval { radii, .. } if radii[0] == radii[1] => "圆",
        Figure::Oval { .. } => "椭圆",
        Figure::School { kind, .. } => school::get(kind).map_or(kind, |template| template.name),
        Figure::Contour(_) => "规整轮廓",
    }
}

pub(super) fn update(window: &RnAppWindow, canvas: &RnCanvas, flags: &WidgetFlags) {
    let Some(chrome) = chrome(window) else { return };
    if window.active_tab_canvas().as_ref() != Some(canvas) {
        return;
    }
    chrome.update_geometry_tool(window, canvas, flags);
    if flags.view_modified
        || flags.zoomed
        || flags.zoomed_temporarily
        || flags.store_modified
        || flags.refresh_ui
    {
        chrome.refresh_board_controls(canvas);
    }
    if !flags.redraw {
        return;
    }
    let Some(choices) = canvas.engine_mut().take_classroom_geometry_choices() else {
        return;
    };
    chrome.clear_candidates();
    if choices.figures().is_empty() {
        window
            .overlays()
            .dispatch_toast_text("未找到明确图形，已保留原笔迹", Some(Duration::from_secs(3)));
        return;
    }

    // Put candidates above the dock so the teacher can see the actual ink while choosing.
    let names: Vec<_> = choices
        .figures()
        .iter()
        .map(|fig| figure_name(fig).to_owned())
        .collect();
    let choices = Rc::new(RefCell::new(Some(choices)));
    let bar = chrome.candidates();
    let sheet = gtk::Box::new(gtk::Orientation::Vertical, 5);
    sheet.add_css_class("ola-candidate-sheet");
    let label = gtk::Label::new(Some("选择要生成的图形"));
    label.set_xalign(0.);
    sheet.append(&label);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    sheet.append(&actions);
    for (index, name) in names.iter().enumerate() {
        let button = gtk::Button::with_label(name);
        if index == 0 {
            button.add_css_class("ola-choice-primary");
        }
        button.connect_clicked(glib::clone!(
            #[weak]
            window,
            #[weak]
            canvas,
            #[strong]
            choices,
            #[strong]
            name,
            move |_| {
                if let Some(chrome) = super::classroom::chrome(&window) {
                    chrome.clear_candidates();
                }
                let Some(choices) = choices.borrow_mut().take() else {
                    return;
                };
                let result = canvas
                    .engine_mut()
                    .apply_classroom_geometry_choice(choices, index);
                match result {
                    Ok(flags) => {
                        canvas.emit_handle_widget_flags(flags);
                        window.overlays().dispatch_toast_text(
                            &format!("已转为{name}"),
                            Some(Duration::from_secs(2)),
                        );
                        canvas.grab_focus();
                    }
                    Err(error) => {
                        window.overlays().dispatch_toast_error(&error.to_string());
                    }
                }
            }
        ));
        actions.append(&button);
    }
    let keep = gtk::Button::with_label("保留原样");
    keep.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| if let Some(chrome) = super::classroom::chrome(&window) {
            chrome.clear_candidates();
        }
    ));
    actions.append(&keep);
    bar.append(&sheet);
    bar.set_visible(true);
}
