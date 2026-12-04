use crate::{RnAppWindow, RnCanvas};
use adw::prelude::*;
use gtk4::{self as gtk, glib};
use p2d::math::Vector2;
use rnote_compose::Color;
use rnote_engine::{
    document::background::PatternStyle,
    pens::selector::geometry_fit::{Figure, school},
};

thread_local! {
    static STYLE: std::cell::OnceCell<()> = const { std::cell::OnceCell::new() };
}

const TOOLS: &[(&str, &str)] = &[
    ("line", "线段"),
    ("arrow", "箭头"),
    ("rect", "矩形"),
    ("square", "正方形"),
    ("ellipse", "椭圆"),
    ("circle", "圆"),
    ("triangle", "三角形"),
    ("polyline", "折线"),
    ("polygon", "多边形"),
    ("foci_ellipse", "焦点椭圆"),
    ("quadbez", "二次贝塞尔"),
    ("cubbez", "三次贝塞尔"),
    ("grid", "网格"),
    ("coord_system_2d", "二维坐标系"),
    ("quadrant_coord_system_2d", "单象限坐标系"),
    ("coord_system_3d", "三维坐标系"),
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
    let header = window.main_header().headerbar();
    header.add_css_class("ola-header");
    let mark = gtk::Image::from_resource("/com/github/flxzt/rnote/icons/scalable/apps/rnote.svg");
    mark.set_pixel_size(28);
    header.pack_start(&mark);
    type Action = fn(&RnAppWindow);
    let buttons: [(&str, Action); 3] = [
        ("课堂连接", super::classroom_login::show_connection),
        ("云盘", super::classroom_cloud::show_drive),
        ("组件库", show_catalog),
    ];
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    toolbar.add_css_class("ola-actions");
    for (label, action) in buttons {
        let button = gtk::Button::with_label(label);
        button.add_css_class("flat");
        if label == "云盘" {
            button.add_css_class("ola-library");
        }
        button.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| action(&window)
        ));
        toolbar.append(&button);
    }
    toolbar.append(&background_menu(window));
    header.pack_end(&toolbar);
}

/// Apply the classroom paper via Rnote's document and background renderer.
fn background_menu(window: &RnAppWindow) -> gtk::MenuButton {
    let menu = gtk::MenuButton::builder().label("底板").build();
    let popover = gtk::Popover::new();
    let options = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let paper = gtk::Button::with_label("欧拉米色点阵");
    let settings = gtk::Button::with_label("打开完整底板设置");
    options.append(&paper);
    options.append(&settings);
    popover.set_child(Some(&options));
    menu.set_popover(Some(&popover));
    paper.connect_clicked(glib::clone!(
        #[weak]
        window,
        #[weak]
        popover,
        move |_| {
            let Some(canvas) = window.active_tab_canvas() else {
                return;
            };
            let flags = {
                let mut engine = canvas.engine_mut();
                let background = &mut engine.document.config.background;
                background.color = Color::new(252. / 255., 250. / 255., 243. / 255., 1.);
                background.pattern = PatternStyle::Dots;
                background.pattern_color = Color::new(189. / 255., 201. / 255., 183. / 255., 0.55);
                background.pattern_size = Vector2::new(22., 22.);
                let mut flags = engine.background_rendering_regenerate();
                flags.store_modified = true;
                flags.refresh_ui = true;
                flags
            };
            canvas.emit_handle_widget_flags(flags);
            popover.popdown();
        }
    ));
    settings.connect_clicked(glib::clone!(
        #[weak]
        window,
        #[weak]
        popover,
        move |_| {
            window
                .sidebar()
                .sidebar_stack()
                .set_visible_child_name("settings_page");
            window.split_view().set_show_sidebar(true);
            popover.popdown();
        }
    ));
    menu
}

fn show_catalog(window: &RnAppWindow) {
    let Some(canvas) = window.active_tab_canvas() else {
        window.overlays().dispatch_toast_error("请先新建或打开板书");
        return;
    };
    let dialog = gtk::Window::builder()
        .title("课堂组件库")
        .transient_for(window)
        .modal(true)
        .default_width(390)
        .default_height(590)
        .build();
    dialog.add_css_class("ola-panel");
    let body = gtk::Box::new(gtk::Orientation::Vertical, 9);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    body.set_margin_start(12);
    body.set_margin_end(12);

    let search = gtk::SearchEntry::builder()
        .placeholder_text("搜索组件")
        .build();
    body.append(&search);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    let choices = TOOLS.iter().map(|(key, label)| (*key, *label, *key)).chain(
        school::CATALOG
            .iter()
            .filter(|t| !TOOLS.iter().any(|(key, _)| *key == t.key))
            .map(|t| (t.key, t.name, t.terms)),
    );
    for (key, name, terms) in choices {
        let button = gtk::Button::with_label(name);
        button.set_widget_name(key);
        button.set_tooltip_text(Some(terms));
        button.set_halign(gtk::Align::Fill);
        button.add_css_class("flat");
        button.connect_clicked(glib::clone!(
            #[weak]
            window,
            #[weak]
            canvas,
            #[weak]
            dialog,
            move |_| {
                let result = {
                    let mut engine = canvas.engine_mut();
                    let center = engine.camera.viewport_center();
                    let width = 160. / engine.camera.total_zoom().max(0.2);
                    engine.insert_classroom_component(key, center, width)
                };
                match result {
                    Ok(flags) => {
                        canvas.emit_handle_widget_flags(flags);
                        dialog.close();
                        canvas.grab_focus();
                    }
                    Err(error) => {
                        window.overlays().dispatch_toast_error(&error.to_string());
                    }
                }
            }
        ));
        list.append(&button);
    }
    list.set_filter_func(glib::clone!(
        #[weak]
        search,
        #[upgrade_or]
        true,
        move |row| {
            let query = search.text().trim().to_lowercase();
            row.child()
                .and_downcast::<gtk::Button>()
                .is_some_and(|button| {
                    [
                        button.label(),
                        button.tooltip_text(),
                        Some(button.widget_name()),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|text| text.to_lowercase().contains(&query))
                })
        }
    ));
    search.connect_search_changed(glib::clone!(
        #[weak]
        list,
        move |_| list.invalidate_filter()
    ));
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    body.append(&scroll);
    dialog.set_child(Some(&body));
    dialog.present();
}

fn figure_name(figure: &Figure) -> &str {
    match figure {
        Figure::Line(_) => "线段",
        Figure::Triangle(_) => "三角形",
        Figure::Rectangle(_) => "矩形",
        Figure::Oval { radii, .. } if radii[0] == radii[1] => "圆",
        Figure::Oval { .. } => "椭圆",
        Figure::School { kind, .. } => school::get(kind).map_or(kind, |template| template.name),
    }
}

pub(super) fn show_geometry_choices(window: &RnAppWindow, canvas: &RnCanvas) {
    let Some(choices) = canvas.engine_mut().take_classroom_geometry_choices() else {
        return;
    };
    let dialog = adw::AlertDialog::new(
        Some("选择几何图形"),
        Some("选择一个识别结果，或保留原笔迹。"),
    );
    for (index, figure) in choices.figures().iter().enumerate() {
        dialog.add_response(&index.to_string(), figure_name(figure));
    }
    dialog.add_response("keep", "保留原样");
    dialog.set_close_response("keep");
    let window = window.downgrade();
    let canvas = canvas.downgrade();
    glib::spawn_future_local(async move {
        let Some(window) = window.upgrade() else {
            return;
        };
        let Ok(index) = dialog.choose_future(Some(&window)).await.parse::<usize>() else {
            return;
        };
        let Some(canvas) = canvas.upgrade() else {
            return;
        };
        let result = canvas
            .engine_mut()
            .apply_classroom_geometry_choice(choices, index);
        match result {
            Ok(flags) => canvas.emit_handle_widget_flags(flags),
            Err(error) => {
                window.overlays().dispatch_toast_error(&error.to_string());
            }
        }
    });
}
