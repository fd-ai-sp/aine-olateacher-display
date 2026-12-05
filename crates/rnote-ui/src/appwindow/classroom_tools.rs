use super::{classroom, classroom_chrome::icon, classroom_cloud, classroom_login};
use crate::RnAppWindow;
use adw::prelude::*;
use gtk4::{self as gtk, gdk, gio, glib};
use p2d::math::Vector2;
use rnote_compose::{
    Color, Style,
    builders::PenPathBuilderType,
    penpath::{Element, PenPath},
    style::{Composer, PressureCurve, textured::TexturedDotsDistribution},
};
use rnote_engine::{
    document::background::PatternStyle,
    ext::GdkRGBAExt,
    pens::{
        PenStyle,
        pensconfig::{
            brushconfig::{BrushConfig, BrushStyle},
            eraserconfig::EraserStyle,
            selectorconfig::SelectorStyle,
            toolsconfig::ToolStyle,
        },
    },
    strokes::textstroke::{FontStyle, TextAlignment, TextAttribute, TextStyle},
};
use std::{cell::Cell, f64::consts::TAU, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Select,
    SelectionActions,
    Brush,
    BrushSettings,
    Color,
    Eraser,
    More,
    BoardFiles,
    Display,
    Paper,
    Text,
    Emoji,
    Assist,
    SpaceOptions,
    Clipboard,
}

const INKS: &[(&str, &str)] = &[
    ("墨黑", "#2e4438"),
    ("松绿", "#177a5c"),
    ("蓝色", "#2c6594"),
    ("赭红", "#ad563b"),
    ("金黄", "#d99a12"),
];

const SIZE_KEY: &str = "classroom-large-controls";

#[derive(Clone, Copy)]
pub(super) enum ResourcePanel {
    Connection,
    Drive,
    Catalog,
}

impl ResourcePanel {
    fn name(self) -> &'static str {
        match self {
            Self::Connection => "connection",
            Self::Drive => "drive",
            Self::Catalog => "catalog",
        }
    }
}

#[derive(Debug)]
pub(super) struct DockMenus {
    window: glib::WeakRef<RnAppWindow>,
    owner: glib::WeakRef<gtk::Button>,
    more: glib::WeakRef<gtk::Button>,
    popup: gtk::Box,
    contents: gtk::Stack,
    body: gtk::Box,
    tip: gtk::DrawingArea,
    tip_x: Cell<f64>,
    touch_anchor: Cell<Option<gtk::graphene::Point>>,
    connected: Cell<bool>,
    drive_count: Cell<usize>,
}

impl DockMenus {
    pub(super) fn new(window: &RnAppWindow) -> Rc<Self> {
        if window
            .app()
            .app_settings()
            .is_some_and(|settings| settings.boolean(SIZE_KEY))
        {
            window
                .overlays()
                .toolbar_overlay()
                .add_css_class("ola-large-screen");
        }
        let cloud_save = gio::SimpleAction::new("ola-save-to-cloud", None);
        cloud_save.connect_activate(glib::clone!(
            #[weak]
            window,
            move |_, _| classroom_cloud::show_board_save(&window)
        ));
        window.add_action(&cloud_save);

        let popup = column(0);
        popup.set_widget_name("ola-tool-popup");
        popup.set_limit_events(true);
        popup.add_css_class("ola-mini-pop");
        popup.set_visible(false);
        let body = column(6);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(true)
            .propagate_natural_height(true)
            .max_content_height(390)
            .child(&body)
            .build();
        scroll.add_css_class("ola-popup-card");
        let contents = gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .build();
        contents.add_named(&scroll, Some("tools"));
        popup.append(&contents);
        let tip = gtk::DrawingArea::builder()
            .content_height(8)
            .hexpand(true)
            .can_target(false)
            .build();
        popup.append(&tip);
        let menus = Rc::new(Self {
            window: window.downgrade(),
            owner: glib::WeakRef::new(),
            more: glib::WeakRef::new(),
            popup,
            contents,
            body,
            tip,
            tip_x: Cell::new(0.),
            touch_anchor: Cell::new(None),
            connected: Cell::new(false),
            drive_count: Cell::new(0),
        });
        // Dismiss the popup while letting the same press reach the next tool or the canvas.
        let dismiss = gtk::GestureClick::new();
        dismiss.set_button(0);
        dismiss.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&menus);
        let parent = window.downgrade();
        dismiss.connect_pressed(move |_, _, x, y| {
            let (Some(menus), Some(window)) = (weak.upgrade(), parent.upgrade()) else {
                return;
            };
            if !menus.popup.is_visible()
                || AdwApplicationWindowExt::visible_dialog(&window).is_some()
            {
                return;
            }
            let owner = menus.owner.upgrade();
            let keep = window
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|widget| {
                    widget == *menus.popup.upcast_ref::<gtk::Widget>()
                        || widget.is_ancestor(&menus.popup)
                        || owner.as_ref().is_some_and(|owner| {
                            widget == *owner.upcast_ref::<gtk::Widget>()
                                || widget.is_ancestor(owner)
                        })
                });
            if !keep {
                menus.close(false);
            }
        });
        window.add_controller(dismiss);
        // A popover has its own event boundary, including when an entry has focus.
        for target in [window.upcast_ref::<gtk::Widget>(), menus.popup.upcast_ref()] {
            let escape = gtk::EventControllerKey::new();
            escape.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = Rc::downgrade(&menus);
            escape.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape
                    && let Some(menus) = weak.upgrade().filter(|menus| menus.popup.is_visible())
                    && menus.window.upgrade().is_some_and(|window| {
                        AdwApplicationWindowExt::visible_dialog(&window).is_none()
                    })
                {
                    menus.close(true);
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            target.add_controller(escape);
        }
        menus
    }

    pub(super) fn set_connected(&self, connected: bool) {
        self.connected.set(connected);
        if !connected {
            self.set_drive_count(0);
        }
    }

    pub(super) fn set_drive_count(&self, count: usize) {
        self.drive_count.set(count);
    }

    /// Anchor the menu in the board's GTK overlay so its options share the
    /// same Windows input surface as the dock.
    pub(super) fn mount(self: &Rc<Self>, overlay: &gtk::Overlay) {
        overlay.add_overlay(&self.popup);
        let weak = Rc::downgrade(self);
        overlay.connect_get_child_position(move |overlay, child| {
            let menus = weak.upgrade()?;
            if child != menus.popup.upcast_ref::<gtk::Widget>() {
                return None;
            }
            let edge = 7;
            let available_width = (overlay.width() - 2 * edge).max(1);
            let width = child
                .measure(gtk::Orientation::Horizontal, -1)
                .1
                .min(available_width);
            if let Some(point) = menus.touch_anchor.get() {
                let height = child
                    .measure(gtk::Orientation::Vertical, width)
                    .1
                    .min((overlay.height() - 2 * edge).max(1));
                let x = (point.x().round() as i32 - width / 2)
                    .clamp(edge, (overlay.width() - width - edge).max(edge));
                let touch_y = point.y().round() as i32;
                let above = touch_y - height - 12;
                let y = (if above >= edge { above } else { touch_y + 12 })
                    .clamp(edge, (overlay.height() - height - edge).max(edge));
                return Some(gdk::Rectangle::new(x, y, width, height));
            }
            let anchor = menus.owner.upgrade()?.compute_bounds(overlay)?;
            let bottom = anchor.y().round() as i32;
            let height = child
                .measure(gtk::Orientation::Vertical, width)
                .1
                .min((bottom - edge).max(1));
            let center = f64::from(anchor.x() + anchor.width() * 0.5);
            let x = ((center - f64::from(width) * 0.5).round() as i32)
                .clamp(edge, (overlay.width() - width - edge).max(edge));
            menus
                .tip_x
                .set((center - f64::from(x)).clamp(12., f64::from(width).max(24.) - 12.));
            menus.tip.queue_draw();
            Some(gdk::Rectangle::new(x, bottom - height, width, height))
        });
        let weak = Rc::downgrade(self);
        self.tip.set_draw_func(move |_, cx, _, _| {
            let Some(menus) = weak.upgrade() else { return };
            let x = menus.tip_x.get();
            cx.move_to(x - 7., 0.);
            cx.line_to(x, 7.);
            cx.line_to(x + 7., 0.);
            cx.set_source_rgb(0.992, 0.988, 0.976);
            let _ = cx.fill_preserve();
            cx.set_source_rgb(0.812, 0.851, 0.8);
            cx.set_line_width(1.);
            let _ = cx.stroke();
        });
    }

    pub(super) fn bind(self: &Rc<Self>, anchor: &impl IsA<gtk::Button>, page: Page) {
        if page == Page::More {
            self.more.set(Some(anchor.as_ref()));
        }
        let menus = self.clone();
        anchor
            .as_ref()
            .connect_clicked(move |button| menus.toggle(button, page));
    }

    fn toggle(self: &Rc<Self>, anchor: &gtk::Button, page: Page) {
        if self.popup.is_visible()
            && self.owner.upgrade().as_ref() == Some(anchor)
            && self.contents.visible_child_name().as_deref() == Some("tools")
        {
            self.close(true);
            return;
        }
        self.open(anchor, page);
    }

    pub(super) fn open_paper(self: &Rc<Self>) {
        if let Some(anchor) = self.more.upgrade() {
            self.open(&anchor, Page::Paper);
        }
    }

    pub(super) fn open_clipboard(self: &Rc<Self>, position: gtk::graphene::Point) {
        self.close(false);
        self.touch_anchor.set(Some(position));
        self.tip.set_visible(false);
        self.contents.set_visible_child_name("tools");
        self.show(Page::Clipboard);
        self.popup.set_visible(true);
        self.popup.queue_allocate();
    }

    pub(super) fn open_resource(&self, panel: ResourcePanel, body: &gtk::Box) -> bool {
        let Some(anchor) = self.more.upgrade() else {
            return false;
        };
        self.close(false);
        self.owner.set(Some(&anchor));
        self.contents.add_named(body, Some(panel.name()));
        self.contents.set_visible_child(body);
        self.popup.set_visible(true);
        true
    }

    pub(super) fn close_resource(&self, panel: ResourcePanel) {
        if self.contents.child_by_name(panel.name()).is_some() {
            self.close(true);
        }
    }

    pub(super) fn close_open_resource(&self) {
        if self
            .contents
            .visible_child_name()
            .is_some_and(|page| page != "tools")
        {
            self.close(true);
        }
    }

    fn open(self: &Rc<Self>, anchor: &gtk::Button, page: Page) {
        if let Some(window) = self.window.upgrade()
            && let Some(chrome) = super::classroom::chrome(&window)
        {
            chrome.cancel_placement();
        }
        self.close(false);
        self.owner.set(Some(anchor));
        self.contents.set_visible_child_name("tools");
        self.show(page);
        self.popup.set_visible(true);
    }

    fn close(&self, focus: bool) {
        let touch_menu_was_open = self.touch_anchor.take().is_some();
        if focus {
            if let Some(owner) = self.owner.upgrade() {
                owner.grab_focus();
            } else if touch_menu_was_open
                && let Some(canvas) = self.window.upgrade().and_then(|w| w.active_tab_canvas())
            {
                canvas.grab_focus();
            }
        }
        self.owner.set(None::<&gtk::Button>);
        // Detach the current resource view to release its UI and pending actions.
        if self
            .contents
            .visible_child_name()
            .is_some_and(|page| page != "tools")
            && let Some(resource) = self.contents.visible_child()
        {
            self.contents.remove(&resource);
        }
        self.popup.set_visible(false);
        self.tip.set_visible(true);
    }

    fn show(self: &Rc<Self>, page: Page) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        tracing::info!(menu = ?page, "Opening whiteboard tool menu");
        super::classroom_chrome::clear(&self.body);
        match page {
            Page::Select => self.selection(&window),
            Page::SelectionActions => self.selection_actions(&window),
            Page::Brush => self.brush_menu(&window),
            Page::BrushSettings => self.brush_settings(&window),
            Page::Color => self.color_menu(&window),
            Page::Eraser => self.eraser_menu(&window),
            Page::More => self.more(),
            Page::BoardFiles => self.board_files(&window),
            Page::Display => self.display_options(&window),
            Page::Paper => self.paper_settings(&window),
            Page::Text => self.text_menu(&window),
            Page::Emoji => self.emoji(),
            Page::Assist => self.assist(&window),
            Page::SpaceOptions => self.space_options(&window),
            Page::Clipboard => self.clipboard(&window),
        }
    }

    fn option(
        self: &Rc<Self>,
        title: &str,
        class: &str,
        chosen: bool,
        action: impl Fn(&Rc<Self>, &RnAppWindow) + 'static,
    ) -> gtk::Button {
        let button = gtk::Button::with_label(title);
        button.update_property(&[gtk::accessible::Property::Label(title)]);
        button.add_css_class(class);
        if chosen {
            button.add_css_class("chosen");
        }
        let weak = Rc::downgrade(self);
        button.connect_clicked(move |_| {
            if let Some(menus) = weak.upgrade()
                && let Some(window) = menus.window.upgrade()
            {
                action(&menus, &window);
            }
        });
        button
    }

    fn tile(
        self: &Rc<Self>,
        title: &str,
        symbol: &str,
        chosen: bool,
        action: impl Fn(&Rc<Self>, &RnAppWindow) + 'static,
    ) -> gtk::Button {
        let tile = self.option(title, "ola-tool-tile", chosen, action);
        let body = column(3);
        let art = if let Some(name) = symbol.strip_prefix("ola:") {
            icon(name, 24)
        } else {
            let art = gtk::Image::from_icon_name(symbol);
            art.set_pixel_size(23);
            art
        };
        body.append(&art);
        body.append(&gtk::Label::new(Some(title)));
        tile.set_child(Some(&body));
        tile
    }

    fn link(self: &Rc<Self>, title: &str, page: Page, back: bool) -> gtk::Button {
        let button = self.option(
            title,
            if back {
                "ola-menu-back"
            } else {
                "ola-menu-link"
            },
            false,
            move |menus, _| menus.show(page),
        );
        let line = row(4);
        let caption = gtk::Label::new(Some(title));
        let arrow = icon(if back { "left" } else { "right" }, 15);
        if back {
            line.append(&arrow);
            line.append(&caption);
        } else {
            line.append(&caption);
            line.append(&arrow);
        }
        button.set_child(Some(&line));
        button
    }

    fn selection(self: &Rc<Self>, window: &RnAppWindow) {
        let style = window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .style;
        let cells = [
            ("单选", "ola:cursor", SelectorStyle::Single),
            (
                "矩形框选",
                "pen-selector-rectangle-symbolic",
                SelectorStyle::Rectangle,
            ),
            (
                "套索",
                "pen-selector-polygon-symbolic",
                SelectorStyle::Polygon,
            ),
            (
                "划线选择",
                "pen-selector-intersectingpath-symbolic",
                SelectorStyle::IntersectingPath,
            ),
        ]
        .into_iter()
        .map(|(title, symbol, mode)| {
            self.tile(title, symbol, mode == style, move |menus, window| {
                window
                    .engine_config()
                    .write()
                    .pens_config
                    .selector_config
                    .style = mode;
                window.set_pen_style(PenStyle::Selector);
                menus.close(false);
            })
        });
        self.body.append(&grid(2, cells));
        self.body
            .append(&self.link("选区操作", Page::SelectionActions, false));
    }

    fn selection_actions(self: &Rc<Self>, window: &RnAppWindow) {
        self.body.append(&self.link("选区操作", Page::Select, true));
        let has_selection = window
            .active_tab_canvas()
            .is_some_and(|canvas| !canvas.engine_ref().nothing_selected());
        let lock = window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .resize_lock_aspectratio;
        let mut buttons = vec![];
        for (label, action) in [
            ("全选", "win.selection-select-all"),
            ("取消选择", "win.selection-deselect-all"),
            ("复制选区", "win.selection-duplicate"),
            ("删除选区", "win.selection-trash"),
            ("反转亮度", "win.selection-invert-color"),
        ] {
            let button = self.option(label, "ola-menu-key", false, move |menus, window| {
                let _ = gtk::prelude::WidgetExt::activate_action(window, action, None);
                menus.show(Page::SelectionActions);
            });
            button.set_sensitive(has_selection || label == "全选");
            buttons.push(button);
        }
        buttons.push(self.option(
            "锁定比例",
            "ola-menu-key",
            lock,
            move |menus, window| {
                window
                    .engine_config()
                    .write()
                    .pens_config
                    .selector_config
                    .resize_lock_aspectratio = !lock;
                menus.show(Page::SelectionActions);
            },
        ));
        self.body.append(&grid(2, buttons));
    }

    fn brush_menu(self: &Rc<Self>, window: &RnAppWindow) {
        let brush = window
            .engine_config()
            .read()
            .pens_config
            .brush_config
            .clone();
        self.body.append(&grid(
            3,
            [
                (
                    "实线笔",
                    "pen-brush-style-solid-symbolic",
                    BrushStyle::Solid,
                ),
                (
                    "马克笔",
                    "pen-brush-style-marker-symbolic",
                    BrushStyle::Marker,
                ),
                (
                    "纹理笔",
                    "pen-brush-style-textured-symbolic",
                    BrushStyle::Textured,
                ),
            ]
            .into_iter()
            .map(|(name, symbol, style)| {
                self.tile(name, symbol, style == brush.style, move |menus, window| {
                    window
                        .engine_config()
                        .write()
                        .pens_config
                        .brush_config
                        .style = style;
                    menus.close(false);
                })
            }),
        ));
        let sizes = match brush.style {
            BrushStyle::Solid => [2., 4.1, 8.],
            BrushStyle::Marker => [7., 12., 20.],
            BrushStyle::Textured => [4., 8., 14.],
        };
        let style = brush.style_for_current_options();
        let zoom = window
            .active_tab_canvas()
            .map_or(1., |canvas| canvas.engine_ref().camera.total_zoom());
        let sample_area = (brush_sample_thickness(&style, sizes[2], zoom) + 4.)
            .ceil()
            .clamp(14., 128.) as i32;
        let widths = row(4);
        widths.add_css_class("ola-menu-rule");
        widths.append(&gtk::Label::new(Some("线宽")));
        for (i, width) in sizes.into_iter().enumerate() {
            let title = ["细线", "中线", "粗线"][i];
            let button = self.option(
                title,
                "ola-menu-key",
                (width - brush_width(&brush)).abs() < 0.01,
                move |menus, window| {
                    set_brush_width(window, width);
                    menus.show(Page::Brush);
                },
            );
            button.set_child(Some(&brush_width_sample(
                style.clone(),
                width,
                zoom,
                sample_area,
            )));
            widths.append(&button);
        }
        let settings = self.option("画笔设置", "ola-menu-key", false, |menus, _| {
            menus.show(Page::BrushSettings)
        });
        settings.set_icon_name("settings-symbolic");
        widths.append(&settings);
        self.body.append(&widths);
    }

    fn brush_settings(self: &Rc<Self>, window: &RnAppWindow) {
        let brush = window
            .engine_config()
            .read()
            .pens_config
            .brush_config
            .clone();
        self.body.append(&self.link("画笔设置", Page::Brush, true));
        self.body.append(&slider(
            window,
            "线宽",
            1.,
            60.,
            brush_width(&brush),
            set_brush_width,
        ));
        let builders = [
            PenPathBuilderType::Simple,
            PenPathBuilderType::Curved,
            PenPathBuilderType::Modeled,
        ];
        self.body.append(&field(
            window,
            "笔迹建模",
            &["原始", "平滑曲线", "模拟笔迹"],
            brush.builder_type as u32,
            move |window, i| {
                window
                    .engine_config()
                    .write()
                    .pens_config
                    .brush_config
                    .builder_type = builders[i]
            },
        ));
        if brush.style != BrushStyle::Marker {
            let curves = [
                PressureCurve::Const,
                PressureCurve::Linear,
                PressureCurve::Sqrt,
                PressureCurve::Cbrt,
                PressureCurve::Pow2,
                PressureCurve::Pow3,
            ];
            let selected = if brush.style == BrushStyle::Textured {
                brush.textured_options.pressure_curve
            } else {
                brush.solid_options.pressure_curve
            };
            self.body.append(&field(
                window,
                "压感曲线",
                &["固定", "线性", "平方根", "立方根", "平方", "立方"],
                selected as u32,
                move |window, i| {
                    let shared = window.engine_config();
                    let mut config = shared.write();
                    let brush = &mut config.pens_config.brush_config;
                    match brush.style {
                        BrushStyle::Textured => brush.textured_options.pressure_curve = curves[i],
                        _ => brush.solid_options.pressure_curve = curves[i],
                    }
                },
            ));
        }
        if brush.style == BrushStyle::Textured {
            self.body.append(&slider(
                window,
                "纹理密度",
                1.,
                100.,
                brush.textured_options.density,
                |window, value| {
                    window
                        .engine_config()
                        .write()
                        .pens_config
                        .brush_config
                        .textured_options
                        .density = value;
                },
            ));
            let types = [
                TexturedDotsDistribution::Normal,
                TexturedDotsDistribution::Uniform,
                TexturedDotsDistribution::Exponential,
                TexturedDotsDistribution::ReverseExponential,
            ];
            let selected = types
                .iter()
                .position(|v| {
                    std::mem::discriminant(v)
                        == std::mem::discriminant(&brush.textured_options.distribution)
                })
                .unwrap_or(0);
            self.body.append(&field(
                window,
                "颗粒分布",
                &["正态", "均匀", "向内集中", "向外集中"],
                selected as u32,
                move |window, i| {
                    window
                        .engine_config()
                        .write()
                        .pens_config
                        .brush_config
                        .textured_options
                        .distribution = types[i]
                },
            ));
        }
    }

    fn eraser_menu(self: &Rc<Self>, window: &RnAppWindow) {
        let style = window
            .engine_config()
            .read()
            .pens_config
            .eraser_config
            .style;
        let modes = [
            (
                "分段擦",
                "pen-eraser-split-colliding-strokes-symbolic",
                EraserStyle::SplitCollidingStrokes,
            ),
            (
                "整对象擦",
                "pen-eraser-trash-colliding-strokes-symbolic",
                EraserStyle::TrashCollidingStrokes,
            ),
        ]
        .into_iter()
        .map(|(label, symbol, mode)| {
            self.tile(
                label,
                symbol,
                mode as u32 == style as u32,
                move |menus, window| {
                    window
                        .engine_config()
                        .write()
                        .pens_config
                        .eraser_config
                        .style = mode;
                    menus.close(false);
                },
            )
        });
        let clear = self.tile(
            "清屏",
            "edit-clear-all-symbolic",
            false,
            |menus, window| {
                menus.close(true);
                super::classroom_chrome::clear_current_page(window);
            },
        );
        self.body.append(&grid(3, modes.chain([clear])));
    }

    fn color_menu(self: &Rc<Self>, window: &RnAppWindow) {
        let title = gtk::Label::new(Some("笔色"));
        title.set_xalign(0.);
        title.add_css_class("ola-popup-caption");
        self.body.append(&title);
        let palette = row(3);
        let current = window.overlays().colorpicker().stroke_color();
        for &(name, hex) in INKS {
            let color = gdk::RGBA::parse(hex).unwrap();
            let button = self.option(
                name,
                "ola-palette-color",
                color == current,
                move |menus, window| {
                    window.overlays().colorpicker().set_stroke_color(color);
                    menus.close(false);
                },
            );
            button.set_child(Some(&swatch(move || color, color == current)));
            palette.append(&button);
        }
        let custom = self.option(
            "自选笔色",
            "ola-palette-color",
            false,
            move |menus, window| {
                let parent = window.clone();
                menus.close(false);
                glib::spawn_future_local(async move {
                    if let Ok(value) = gtk::ColorDialog::new()
                        .choose_rgba_future(Some(&parent), Some(&current))
                        .await
                    {
                        parent.overlays().colorpicker().set_stroke_color(value);
                    }
                });
            },
        );
        custom.set_child(Some(&icon("plus", 18)));
        palette.append(&custom);
        self.body.append(&palette);
    }

    fn more(self: &Rc<Self>) {
        self.section("白板工具");
        self.body.append(&grid(
            3,
            [
                ("文字", "pen-typewriter-symbolic", Page::Text),
                ("辅助", "pen-tools-symbolic", Page::Assist),
                (
                    "底板设置",
                    "workspacelistentryicon-pencilandpaper-symbolic",
                    Page::Paper,
                ),
            ]
            .into_iter()
            .map(|(title, symbol, page)| {
                self.tile(title, symbol, false, move |menus, window| {
                    if page == Page::Text {
                        window.set_pen_style(PenStyle::Typewriter);
                    }
                    menus.show(page);
                })
            }),
        ));

        self.section("课堂资源");
        let connected = self.connected.get();
        let connection = self.tile("课堂连接", "ola:monitor", connected, |menus, window| {
            menus.close(true);
            classroom_login::show_connection(window);
        });
        connection.update_property(&[gtk::accessible::Property::Label(if connected {
            "课堂连接（已连接）"
        } else {
            "课堂连接（未连接）"
        })]);
        let drive = self.tile("资料库", "ola:folder", false, |menus, window| {
            menus.close(true);
            classroom_cloud::show_drive(window);
        });
        let count = self.drive_count.get();
        if count > 0
            && let Some(content) = drive.child().and_downcast::<gtk::Box>()
        {
            let badge = gtk::Label::new(Some(&count.to_string()));
            badge.add_css_class("ola-library-count");
            badge.set_halign(gtk::Align::Center);
            content.append(&badge);
        }
        let catalog = self.tile("组件库", "ola:components", false, |menus, window| {
            menus.close(true);
            classroom::show_catalog(window);
        });
        self.body.append(&grid(3, [connection, drive, catalog]));

        self.section("文件与显示");
        self.body.append(&grid(
            2,
            [
                self.tile("板书文件", "ola:folder", false, |menus, _| {
                    menus.show(Page::BoardFiles)
                }),
                self.tile("触屏与视图", "ola:monitor", false, |menus, _| {
                    menus.show(Page::Display)
                }),
            ],
        ));
    }

    fn section(&self, title: &str) {
        let label = gtk::Label::new(Some(title));
        label.add_css_class("ola-more-section");
        label.set_xalign(0.);
        self.body.append(&label);
    }

    fn board_files(self: &Rc<Self>, window: &RnAppWindow) {
        self.body.append(&self.link("板书文件", Page::More, true));
        if let Some(canvas) = window.active_tab_canvas() {
            let name = canvas.doc_title_display();
            let name = match name.as_str() {
                "New Document" | "新建文档" => "随堂板书",
                name => name,
            };
            let title = gtk::Label::new(Some(name));
            title.set_xalign(0.);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_max_width_chars(24);
            title.add_css_class("ola-popup-caption");
            self.body.append(&title);
        }
        self.body.append(&grid(
            2,
            [
                ("保存板书", "save-doc"),
                ("另存到云盘", "ola-save-to-cloud"),
                ("新建板书", "new-doc"),
                ("打开板书…", "open-doc"),
                ("另存为…", "save-doc-as"),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (title, action))| {
                let button = self.option(title, "ola-more-action", false, move |menus, window| {
                    menus.run_window_action(window, action);
                });
                if index == 0 {
                    button.add_css_class("ola-primary");
                }
                button
            }),
        ));
    }

    fn display_options(self: &Rc<Self>, window: &RnAppWindow) {
        self.body.append(&self.link("触屏与视图", Page::More, true));
        let large = window
            .overlays()
            .toolbar_overlay()
            .has_css_class("ola-large-screen");
        self.body.append(&grid(2, [("43 寸", false), ("56 寸", true)].into_iter()
            .map(|(title, size)| {
                self.option(title, "ola-more-action", size == large, move |menus, window| {
                    let overlay = window.overlays().toolbar_overlay();
                    if size {
                        overlay.add_css_class("ola-large-screen");
                    } else {
                        overlay.remove_css_class("ola-large-screen");
                    }
                    if let Some(settings) = window.app().app_settings()
                        && let Err(error) = settings.set_boolean(SIZE_KEY, size)
                    {
                        tracing::warn!(%error, "Unable to remember whiteboard control size");
                    }
                    tracing::info!(inches = if size { 56 } else { 43 }, "Whiteboard control size changed");
                    menus.show(Page::Display);
                })
            })));
        self.body.append(&grid(
            3,
            [
                ("缩小", "zoom-out"),
                ("重置缩放", "zoom-reset"),
                ("放大", "zoom-in"),
            ]
            .into_iter()
            .map(|(title, action)| {
                self.option(title, "ola-menu-key", false, move |menus, window| {
                    menus.run_window_action(window, action);
                })
            }),
        ));
        self.body.append(&self.option(
            "按宽度适应",
            "ola-more-action",
            false,
            |menus, window| {
                menus.run_window_action(window, "zoom-fit-width");
            },
        ));
    }

    fn clipboard(self: &Rc<Self>, window: &RnAppWindow) {
        let has_selection = window
            .active_tab_canvas()
            .is_some_and(|canvas| !canvas.engine_ref().nothing_selected());
        self.body.append(&grid(
            3,
            [
                ("复制", "clipboard-copy", has_selection),
                ("剪切", "clipboard-cut", has_selection),
                ("粘贴", "clipboard-paste-contextmenu", true),
            ]
            .into_iter()
            .map(|(title, action, enabled)| {
                let button = self.option(title, "ola-menu-key", false, move |menus, window| {
                    menus.run_window_action(window, action);
                });
                button.set_sensitive(enabled);
                button
            }),
        ));
    }

    fn run_window_action(&self, window: &RnAppWindow, action: &str) {
        self.close(true);
        gio::prelude::ActionGroupExt::activate_action(window, action, None);
    }

    fn paper_settings(self: &Rc<Self>, window: &RnAppWindow) {
        use super::classroom;

        self.body.append(&self.link("底板设置", Page::More, true));
        let Some(canvas) = window.active_tab_canvas() else {
            return;
        };
        if canvas.engine_ref().document.config.layout != rnote_engine::document::Layout::Infinite {
            self.body.append(&self.option(
                "切换为无限画布",
                "ola-menu-link",
                false,
                |menus, window| {
                    classroom::use_infinite_canvas(window);
                    menus.close(false);
                },
            ));
        }
        let background = canvas.engine_ref().document.config.background;
        let choices = [
            ("纯色", PatternStyle::None),
            ("横线", PatternStyle::Lines),
            ("网格", PatternStyle::Grid),
            ("点阵", PatternStyle::Dots),
            ("等距网格", PatternStyle::IsometricGrid),
            ("等距点阵", PatternStyle::IsometricDots),
        ];
        self.body.append(&grid(
            3,
            choices.into_iter().map(|(name, pattern)| {
                self.option(
                    name,
                    "ola-menu-key",
                    pattern == background.pattern,
                    move |menus, window| {
                        classroom::change_paper(window, |paper| paper.pattern = pattern);
                        menus.show(Page::Paper);
                    },
                )
            }),
        ));
        self.body.append(&paper_color(
            window,
            "底色",
            background.color,
            |window, color| {
                classroom::change_paper(window, |paper| paper.color = color);
            },
        ));
        if background.pattern != PatternStyle::None {
            self.body.append(&paper_color(
                window,
                "图案颜色",
                background.pattern_color,
                |window, color| {
                    classroom::change_paper(window, |paper| paper.pattern_color = color);
                },
            ));
            if matches!(background.pattern, PatternStyle::Grid | PatternStyle::Dots) {
                self.body.append(&slider(
                    window,
                    "横向间距",
                    5.,
                    100.,
                    background.pattern_size.x,
                    |window, value| {
                        classroom::change_paper(window, |paper| paper.pattern_size.x = value);
                    },
                ));
            }
            self.body.append(&slider(
                window,
                "纵向间距",
                5.,
                100.,
                background.pattern_size.y,
                |window, value| {
                    classroom::change_paper(window, |paper| paper.pattern_size.y = value);
                },
            ));
        }
        let reset = self.option(
            "恢复欧拉底板",
            "ola-menu-link",
            false,
            |menus, window| {
                classroom::apply_paper(window);
                menus.show(Page::Paper);
            },
        );
        self.body.append(&reset);
    }

    fn text_menu(self: &Rc<Self>, window: &RnAppWindow) {
        let style = window
            .engine_config()
            .read()
            .pens_config
            .typewriter_config
            .text_style
            .clone();
        self.body.append(&self.link("文字", Page::More, true));
        let fonts = [
            "Microsoft YaHei",
            "SimSun",
            "KaiTi",
            "Arial",
            "Georgia",
            "Consolas",
        ];
        let families = field(
            window,
            "字体",
            &["微软雅黑", "宋体", "楷体", "Arial", "Georgia", "Consolas"],
            fonts
                .iter()
                .position(|f| *f == style.font_family)
                .unwrap_or(0) as u32,
            move |window, i| text_style(window, move |style| style.font_family = fonts[i].into()),
        );
        self.body.append(&families);
        let sizes = [16., 20., 24., 28., 32., 40., 48., 64., 80.];
        self.body.append(&field(
            window,
            "字号",
            &["16", "20", "24", "28", "32", "40", "48", "64", "80"],
            sizes
                .iter()
                .position(|size| *size == style.font_size)
                .unwrap_or(4) as u32,
            move |window, i| text_style(window, move |style| style.font_size = sizes[i]),
        ));
        let emphasis = row(3);
        emphasis.set_homogeneous(true);
        let bold = style.font_weight >= 650;
        let italic = matches!(style.font_style, FontStyle::Italic);
        let b = self.option("B", "ola-menu-key", bold, move |menus, window| {
            text_style(window, move |style| {
                style.font_weight = if bold { 500 } else { 700 }
            });
            menus.show(Page::Text);
        });
        b.update_property(&[gtk::accessible::Property::Label("粗体")]);
        emphasis.append(&b);
        let i = self.option("I", "ola-menu-key", italic, move |menus, window| {
            text_style(window, move |style| {
                style.font_style = if italic {
                    FontStyle::Regular
                } else {
                    FontStyle::Italic
                }
            });
            menus.show(Page::Text);
        });
        i.update_property(&[gtk::accessible::Property::Label("斜体")]);
        emphasis.append(&i);
        for (mark, title, attribute) in [
            ("U", "下划线", TextAttribute::Underline(true)),
            ("S", "删除线", TextAttribute::Strikethrough(true)),
        ] {
            let button = self.option(mark, "ola-menu-key", false, move |_, window| {
                if let Some(canvas) = window.active_tab_canvas() {
                    let flags = canvas
                        .engine_mut()
                        .text_selection_toggle_attribute(attribute.clone());
                    canvas.emit_handle_widget_flags(flags);
                }
            });
            button.update_property(&[gtk::accessible::Property::Label(title)]);
            emphasis.append(&button);
        }
        self.body.append(&emphasis);
        let align = row(3);
        align.set_homogeneous(true);
        align.add_css_class("ola-menu-rule");
        for (title, icon, mode) in [
            ("左对齐", "text-align-start-symbolic", TextAlignment::Start),
            ("居中", "text-align-center-symbolic", TextAlignment::Center),
            ("右对齐", "text-align-end-symbolic", TextAlignment::End),
            ("两端对齐", "text-align-fill-symbolic", TextAlignment::Fill),
        ] {
            let button = self.option(
                title,
                "ola-menu-key",
                std::mem::discriminant(&style.alignment) == std::mem::discriminant(&mode),
                move |menus, window| {
                    text_style(window, move |style| style.alignment = mode);
                    menus.show(Page::Text);
                },
            );
            button.set_icon_name(icon);
            align.append(&button);
        }
        let emoji = self.option("表情符号", "ola-menu-key", false, |menus, _| {
            menus.show(Page::Emoji)
        });
        emoji.set_icon_name("emojichooser-symbolic");
        align.append(&emoji);
        self.body.append(&align);
    }

    fn emoji(self: &Rc<Self>) {
        self.body.append(&self.link("表情符号", Page::Text, true));
        self.body.append(&grid(
            4,
            ["🙂", "⭐", "👍", "👏", "✅", "💡", "🎯", "📚"]
                .into_iter()
                .map(|symbol| {
                    self.option(symbol, "ola-menu-key", false, move |menus, window| {
                        if let Some(canvas) = window.active_tab_canvas() {
                            let flags = canvas.engine_mut().insert_text(symbol.to_owned(), None);
                            canvas.emit_handle_widget_flags(flags);
                        }
                        menus.close(false);
                    })
                }),
        ));
    }

    fn assist(self: &Rc<Self>, window: &RnAppWindow) {
        self.body.append(&self.link("辅助", Page::More, true));
        let current = window.engine_config().read().pens_config.tools_config.style;
        let tool_selected = window.pen_style() == PenStyle::Tools;
        self.body.append(&grid(
            2,
            [
                ("激光笔", "pen-tools-laser-symbolic", ToolStyle::Laser),
                (
                    "平移",
                    "pen-tools-offsetcameratool-symbolic",
                    ToolStyle::OffsetCamera,
                ),
                ("缩放", "zoom-in-symbolic", ToolStyle::Zoom),
                (
                    "纵向留白",
                    "pen-tools-verticalspacetool-symbolic",
                    ToolStyle::VerticalSpace,
                ),
            ]
            .into_iter()
            .map(|(name, symbol, tool)| {
                self.tile(
                    name,
                    symbol,
                    tool_selected && current == tool,
                    move |menus, window| {
                        if tool == ToolStyle::VerticalSpace && tool_selected && current == tool {
                            menus.show(Page::SpaceOptions);
                            return;
                        }
                        window
                            .overlays()
                            .penssidebar()
                            .tools_page()
                            .set_tool_style(tool);
                        window.set_pen_style(PenStyle::Tools);
                        menus.close(false);
                    },
                )
            }),
        ));
    }

    fn space_options(self: &Rc<Self>, window: &RnAppWindow) {
        self.body.append(&self.link("纵向留白", Page::Assist, true));
        let value = window
            .engine_config()
            .read()
            .pens_config
            .tools_config
            .verticalspace_tool_config
            .clone();
        for (label, vertical) in [("限定上下页边界", true), ("限定左右页边界", false)]
        {
            let enabled = if vertical {
                value.limit_movement_vertical_borders
            } else {
                value.limit_movement_horizontal_borders
            };
            self.body.append(
                &self.option(label, "ola-menu-key", enabled, move |menus, window| {
                    let shared = window.engine_config();
                    let mut config = shared.write();
                    let space = &mut config.pens_config.tools_config.verticalspace_tool_config;
                    if vertical {
                        space.limit_movement_vertical_borders = !enabled;
                    } else {
                        space.limit_movement_horizontal_borders = !enabled;
                    }
                    drop(config);
                    menus.show(Page::SpaceOptions);
                }),
            );
        }
    }
}

fn row(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, gap)
}
fn column(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, gap)
}

fn grid(columns: i32, widgets: impl IntoIterator<Item = gtk::Button>) -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(4)
        .row_spacing(4)
        .build();
    for (index, widget) in widgets.into_iter().enumerate() {
        grid.attach(
            &widget,
            index as i32 % columns,
            index as i32 / columns,
            1,
            1,
        );
    }
    grid
}

fn field(
    window: &RnAppWindow,
    title: &str,
    choices: &[&str],
    selected: u32,
    action: impl Fn(&RnAppWindow, usize) + 'static,
) -> gtk::Box {
    let line = row(5);
    line.add_css_class("ola-tool-setting");
    let label = gtk::Label::new(Some(title));
    label.set_hexpand(true);
    label.set_xalign(0.);
    let choice = gtk::DropDown::from_strings(choices);
    choice.update_property(&[gtk::accessible::Property::Label(title)]);
    choice.set_selected(selected);
    let count = choices.len();
    choice.connect_selected_notify(glib::clone!(
        #[weak]
        window,
        move |choice| {
            let selected = choice.selected() as usize;
            if selected < count {
                action(&window, selected);
            }
        }
    ));
    line.append(&label);
    line.append(&choice);
    line
}

fn paper_color(
    window: &RnAppWindow,
    title: &str,
    color: Color,
    apply: impl Fn(&RnAppWindow, Color) + 'static,
) -> gtk::Box {
    let line = row(8);
    line.add_css_class("ola-tool-setting");
    let label = gtk::Label::new(Some(title));
    label.set_hexpand(true);
    label.set_xalign(0.);
    let dialog = gtk::ColorDialog::new();
    dialog.set_title(title);
    let button = gtk::ColorDialogButton::new(Some(dialog));
    button.set_rgba(&gdk::RGBA::from_compose_color(color));
    button.update_property(&[gtk::accessible::Property::Label(title)]);
    button.connect_rgba_notify(glib::clone!(
        #[weak]
        window,
        move |button| apply(&window, button.rgba().into_compose_color())
    ));
    line.append(&label);
    line.append(&button);
    line
}

fn slider(
    window: &RnAppWindow,
    title: &str,
    min: f64,
    max: f64,
    value: f64,
    action: impl Fn(&RnAppWindow, f64) + 'static,
) -> gtk::Box {
    let line = row(4);
    line.add_css_class("ola-tool-setting");
    let label = gtk::Label::new(Some(title));
    label.set_width_chars(6);
    label.set_xalign(0.);
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, 1.);
    scale.set_value(value);
    scale.set_draw_value(true);
    scale.set_hexpand(true);
    scale.set_width_request(108);
    scale.update_property(&[gtk::accessible::Property::Label(title)]);
    scale.connect_value_changed(glib::clone!(
        #[weak]
        window,
        move |scale| action(&window, scale.value())
    ));
    line.append(&label);
    line.append(&scale);
    line
}

fn brush_width(brush: &BrushConfig) -> f64 {
    match brush.style {
        BrushStyle::Solid => brush.solid_options.stroke_width,
        BrushStyle::Marker => brush.marker_options.stroke_width,
        BrushStyle::Textured => brush.textured_options.stroke_width,
    }
}

fn brush_sample_thickness(style: &Style, width: f64, zoom: f64) -> f64 {
    let pressure = match style {
        Style::Smooth(options) => options.pressure_curve,
        Style::Textured(options) => options.pressure_curve,
        Style::Rough(_) => PressureCurve::Const,
    };
    pressure.apply(width, Element::PRESSURE_DEFAULT) * zoom
}

fn brush_width_sample(mut style: Style, width: f64, zoom: f64, height: i32) -> gtk::Box {
    style.set_stroke_width(width);
    let sample = gtk::DrawingArea::builder()
        .content_width((height + 12).clamp(30, 62))
        .content_height(height)
        .build();
    sample.set_draw_func(move |_, cx, sample_width, sample_height| {
        let thickness = brush_sample_thickness(&style, width, zoom);
        let half_line = (f64::from(sample_width) - thickness - 2.).max(6.) * 0.5 / zoom;
        let path = PenPath::try_from_elements([
            Element::new(Vector2::new(-half_line, 0.), Element::PRESSURE_DEFAULT),
            Element::new(Vector2::new(half_line, 0.), Element::PRESSURE_DEFAULT),
        ])
        .unwrap();
        let _ = cx.save();
        cx.translate(
            f64::from(sample_width) * 0.5,
            f64::from(sample_height) * 0.5,
        );
        cx.scale(zoom, zoom);
        path.draw_composed(&mut piet_cairo::CairoRenderContext::new(cx), &style);
        let _ = cx.restore();
    });
    let value = gtk::Label::new(Some(&format!("{width}")));
    value.add_css_class("ola-width-value");
    let item = column(1);
    item.append(&sample);
    item.append(&value);
    item
}

fn set_brush_width(window: &RnAppWindow, width: f64) {
    let shared = window.engine_config();
    let mut config = shared.write();
    let brush = &mut config.pens_config.brush_config;
    match brush.style {
        BrushStyle::Solid => brush.solid_options.stroke_width = width,
        BrushStyle::Marker => brush.marker_options.stroke_width = width,
        BrushStyle::Textured => brush.textured_options.stroke_width = width,
    }
}

fn text_style(window: &RnAppWindow, edit: impl Fn(&mut TextStyle)) {
    edit(
        &mut window
            .engine_config()
            .write()
            .pens_config
            .typewriter_config
            .text_style,
    );
    if let Some(canvas) = window.active_tab_canvas() {
        let flags = canvas.engine_mut().text_selection_change_style(edit);
        canvas.emit_handle_widget_flags(flags);
    }
}

pub(super) fn ink_button(window: &RnAppWindow) -> gtk::Button {
    let colors = window.overlays().colorpicker();
    let control = gtk::Button::new();
    control.set_widget_name("ola-ink-trigger");
    control.add_css_class("ola-ink-button");
    control.update_property(&[gtk::accessible::Property::Label("笔色")]);
    let tap = colors.downgrade();
    let dot = swatch(
        move || {
            tap.upgrade()
                .map(|colors| colors.stroke_color())
                .unwrap_or(gdk::RGBA::BLACK)
        },
        true,
    );
    colors.connect_notify_local(
        Some("stroke-color"),
        glib::clone!(
            #[weak]
            dot,
            move |_, _| dot.queue_draw()
        ),
    );
    control.set_child(Some(&dot));
    control
}

fn swatch(color: impl Fn() -> gdk::RGBA + 'static, ring: bool) -> gtk::DrawingArea {
    let widget = gtk::DrawingArea::new();
    widget.set_content_width(27);
    widget.set_content_height(27);
    widget.set_draw_func(move |_, cx, w, h| {
        let (x, y) = (f64::from(w) / 2., f64::from(h) / 2.);
        let circle = |radius| cx.arc(x, y, radius, 0., TAU);
        if ring {
            cx.set_source_rgb(0.67, 0.73, 0.69);
            circle(12.5);
            let _ = cx.fill();
            cx.set_source_rgb(1., 1., 1.);
            circle(11.5);
            let _ = cx.fill();
        }
        let color = color();
        cx.set_source_rgba(
            color.red().into(),
            color.green().into(),
            color.blue().into(),
            color.alpha().into(),
        );
        circle(if ring { 9. } else { 11. });
        let _ = cx.fill();
    });
    widget
}

#[cfg(test)]
#[path = "../../../../tests/classroom/native_tool_menus.rs"]
mod tests;
