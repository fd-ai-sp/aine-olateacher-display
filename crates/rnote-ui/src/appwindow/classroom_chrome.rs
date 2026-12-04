use super::{
    classroom, classroom_cloud, classroom_login,
    classroom_tools::{DockMenus, Page},
};
use crate::{RnAppWindow, RnCanvas};
use adw::prelude::*;
use gtk4::{self as gtk, gdk, gdk_pixbuf, gio, glib, graphene};
use p2d::{
    bounding_volume::{Aabb, BoundingVolume},
    math::Vector2,
};
use rnote_compose::shapes::Shapeable;
use rnote_engine::{
    Drawable, Engine, WidgetFlags,
    document::Layout,
    pens::{PenStyle, pensconfig::selectorconfig::SelectorStyle},
    strokes::ShapeStroke,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drawer {
    Catalog,
    Drive,
}

#[derive(Debug)]
struct BoardView {
    canvas: glib::WeakRef<RnCanvas>,
    zoom: f64,
    offset: Vector2,
}

#[derive(Debug)]
struct ComponentPlacement {
    strokes: Vec<ShapeStroke>,
    bounds: Aabb,
    zoom: f64,
}

#[derive(Debug)]
struct PlacementGhost {
    layer: gtk::Fixed,
    preview: gtk::DrawingArea,
    placement: Rc<RefCell<Option<ComponentPlacement>>>,
}

impl PlacementGhost {
    fn new() -> Self {
        let layer = gtk::Fixed::new();
        layer.set_can_target(false);
        layer.set_overflow(gtk::Overflow::Hidden);
        let preview = gtk::DrawingArea::new();
        preview.set_widget_name("ola-component-preview");
        preview.set_can_target(false);
        preview.set_opacity(0.6);
        preview.set_visible(false);
        layer.put(&preview, 0., 0.);
        let placement: Rc<RefCell<Option<ComponentPlacement>>> = Rc::default();
        let draw = placement.clone();
        preview.set_draw_func(move |_, cx, _, _| {
            let placement = draw.borrow();
            let Some(placement) = placement.as_ref() else {
                return;
            };
            let _ = cx.save();
            cx.scale(placement.zoom, placement.zoom);
            cx.translate(-placement.bounds.mins.x, -placement.bounds.mins.y);
            let mut native = piet_cairo::CairoRenderContext::new(cx);
            for stroke in &placement.strokes {
                let _ = stroke.draw(&mut native, placement.zoom);
            }
            let _ = cx.restore();
        });
        Self {
            layer,
            preview,
            placement,
        }
    }

    fn set(&self, strokes: Vec<ShapeStroke>) {
        let bounds = strokes
            .iter()
            .map(Shapeable::bounds)
            .reduce(|a, b| a.merged(&b))
            .expect("a classroom component has visible geometry")
            .loosened(2.);
        self.placement.replace(Some(ComponentPlacement {
            strokes,
            bounds,
            zoom: 0.,
        }));
    }

    fn move_to(&self, canvas: &RnCanvas, x: f64, y: f64) {
        let mut placement = self.placement.borrow_mut();
        let Some(placement) = placement.as_mut() else {
            return;
        };
        let Some(point) =
            canvas.compute_point(&self.layer, &graphene::Point::new(x as f32, y as f32))
        else {
            return;
        };
        let zoom = canvas.engine_ref().camera.total_zoom();
        if placement.zoom != zoom {
            placement.zoom = zoom;
            let size = placement.bounds.extents() * zoom;
            self.preview.set_content_width(size.x.ceil() as i32);
            self.preview.set_content_height(size.y.ceil() as i32);
            self.preview.queue_draw();
        }
        let offset = placement.bounds.mins * zoom;
        // The bounded preview is drawn only when the component or zoom changes.
        // Pointer motion moves that widget without repainting the board.
        self.layer.move_(
            &self.preview,
            f64::from(point.x()) + offset.x,
            f64::from(point.y()) + offset.y,
        );
        self.preview.set_visible(true);
    }

    fn take(&self) -> Option<Vec<ShapeStroke>> {
        self.preview.set_visible(false);
        self.placement
            .borrow_mut()
            .take()
            .map(|placement| placement.strokes)
    }
}

#[derive(Debug)]
pub(super) struct Chrome {
    canvas_container: adw::ToastOverlay,
    menus: Rc<DockMenus>,
    drawer: gtk::Box,
    open_drawer: Cell<Option<Drawer>>,
    previous_view: RefCell<Option<BoardView>>,
    catalog_button: gtk::Button,
    drive_button: gtk::Button,
    connection_button: gtk::Button,
    count: gtk::Label,
    candidates: gtk::Box,
    placement: PlacementGhost,
    selection_cursor: Option<gdk::Cursor>,
    geometry_cursor: Option<gdk::Cursor>,
    selection_style: Cell<SelectorStyle>,
    geometry_hint: RefCell<Option<adw::Toast>>,
    page_controls: gtk::Box,
    page_number: gtk::Label,
    page_previous: gtk::Button,
    page_next: gtk::Button,
    page_add: gtk::Button,
    zoom_number: gtk::Button,
}

pub(super) fn icon(name: &str, size: i32) -> gtk::Image {
    let image = gtk::Image::new();
    image.set_pixel_size(size);
    set_icon(&image, name, size, "#20342d");
    image
}

/// The classroom icons are line drawings. Load the SVGs directly so the GTK
/// symbolic icon loader does not fill the open paths used by the design.
fn set_icon(image: &gtk::Image, name: &str, size: i32, color: &str) {
    let resource =
        format!("/com/github/flxzt/rnote/icons/scalable/actions/ola-{name}-symbolic.svg");
    let result = (|| -> anyhow::Result<_> {
        let asset = gio::resources_lookup_data(&resource, gio::ResourceLookupFlags::NONE)?;
        let contents = std::str::from_utf8(asset.as_ref())?.replace("#2e3436", color);
        let stream =
            gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(contents.into_bytes()));
        let px = size * 2;
        let pixbuf = gdk_pixbuf::Pixbuf::from_stream_at_scale(
            &stream,
            px,
            px,
            true,
            gio::Cancellable::NONE,
        )?;
        Ok(memory_texture(&pixbuf))
    })();
    match result {
        Ok(texture) => image.set_paintable(Some(&texture)),
        Err(error) => tracing::warn!(icon = name, %error, "Unable to load classroom icon"),
    }
}

fn memory_texture(pixbuf: &gdk_pixbuf::Pixbuf) -> gdk::MemoryTexture {
    let format = if pixbuf.has_alpha() {
        gdk::MemoryFormat::R8g8b8a8
    } else {
        gdk::MemoryFormat::R8g8b8
    };
    gdk::MemoryTexture::new(
        pixbuf.width(),
        pixbuf.height(),
        format,
        &pixbuf.read_pixel_bytes(),
        pixbuf.rowstride() as usize,
    )
}

fn icon_button(name: &str, label: &str, size: i32) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_child(Some(&icon(name, size)));
    button.set_tooltip_text(Some(label));
    button.add_css_class("ola-icon-button");
    button
}

pub(super) fn selection_cursor_texture(pixels: i32) -> Result<gdk::Texture, glib::Error> {
    let svg = glib::Bytes::from_static(include_bytes!(
        "../../data/classroom/icons/ola-selection-cursor.svg"
    ));
    let stream = gio::MemoryInputStream::from_bytes(&svg);
    let image = gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        pixels,
        pixels,
        true,
        gio::Cancellable::NONE,
    )?;
    Ok(memory_texture(&image).upcast())
}

fn selection_cursor() -> Option<gdk::Cursor> {
    const SIZE: i32 = 32;
    const TIP: i32 = 4;
    let system_arrow = gdk::Cursor::from_name("default", None);
    let texture = match selection_cursor_texture(SIZE) {
        Ok(texture) => texture,
        Err(error) => {
            tracing::warn!(%error, "Unable to load the classroom selection cursor");
            return system_arrow;
        }
    };
    let fallback = gdk::Cursor::from_texture(&texture, TIP, TIP, system_arrow.as_ref());
    let cached = RefCell::new(texture);
    Some(
        gdk::Cursor::from_callback(
            move |_, _, scale, width, height, hotspot_x, hotspot_y| {
                *width = SIZE;
                *height = SIZE;
                *hotspot_x = TIP;
                *hotspot_y = TIP;
                let pixels = (f64::from(SIZE) * scale).round() as i32;
                let mut texture = cached.borrow_mut();
                // Render once at the requested device scale and retain the crisp pixels.
                if texture.width() != pixels
                    && let Ok(scaled) = selection_cursor_texture(pixels)
                {
                    *texture = scaled;
                }
                texture.clone()
            },
            Some(&fallback),
        )
        .unwrap_or(fallback),
    )
}

fn label(text: &str, css_class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(css_class);
    label
}

fn labeled_icon(name: &str, title: &str) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.set_halign(gtk::Align::Center);
    content.append(&icon(name, 23));
    content.append(&gtk::Label::new(Some(title)));
    content
}

fn place(
    overlay: &gtk::Overlay,
    widget: &impl IsA<gtk::Widget>,
    horizontal: gtk::Align,
    vertical: gtk::Align,
) {
    widget.set_halign(horizontal);
    widget.set_valign(vertical);
    overlay.add_overlay(widget);
}

impl Chrome {
    pub(super) fn new(window: &RnAppWindow) -> Self {
        let overlay = window.overlays().toolbar_overlay();
        overlay.add_css_class("ola-workspace");
        window.split_view().set_show_sidebar(false);
        window.split_view().set_enable_show_gesture(false);
        let placement = PlacementGhost::new();
        place(
            &overlay,
            &placement.layer,
            gtk::Align::Fill,
            gtk::Align::Fill,
        );

        let (connection_button, drive_button, catalog_button, count) = header(window);
        let (dock, menus) = tools(window);
        place(&overlay, &dock, gtk::Align::Center, gtk::Align::End);
        overlay.set_measure_overlay(&dock, true);

        let candidates = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        candidates.add_css_class("ola-candidates");
        candidates.set_visible(false);

        let navigation = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        navigation.add_css_class("ola-board-control");
        navigation.add_css_class("ola-pages");
        let page_number = label("1 / 1", "ola-board-value");
        let page_previous = icon_button("left", "上一页", 19);
        let page_next = icon_button("right", "下一页", 19);
        let page_add = icon_button("plus", "添加一页", 19);
        page_previous.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| move_page(&window, -1)
        ));
        page_next.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| move_page(&window, 1)
        ));
        page_add.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| add_page(&window)
        ));
        navigation.append(&page_previous);
        navigation.append(&page_number);
        navigation.append(&page_next);
        navigation.append(&page_add);
        place(&overlay, &navigation, gtk::Align::Start, gtk::Align::End);

        let zoom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zoom.add_css_class("ola-board-control");
        zoom.add_css_class("ola-zoom");
        let zoom_number = gtk::Button::with_label("100%");
        zoom_number.set_tooltip_text(Some("重置缩放"));
        zoom_number.add_css_class("ola-board-value");
        zoom_number.set_action_name(Some("win.zoom-reset"));
        let minus = icon_button("minus", "缩小", 19);
        let plus = icon_button("plus", "放大", 19);
        minus.set_action_name(Some("win.zoom-out"));
        plus.set_action_name(Some("win.zoom-in"));
        zoom.append(&minus);
        zoom.append(&zoom_number);
        zoom.append(&plus);
        place(&overlay, &zoom, gtk::Align::End, gtk::Align::End);

        let drawer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        drawer.add_css_class("ola-drawer");
        drawer.set_visible(false);
        place(&overlay, &drawer, gtk::Align::End, gtk::Align::Fill);
        place(&overlay, &candidates, gtk::Align::Center, gtk::Align::End);
        menus.mount(&overlay);

        let compact =
            adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 1020sp").unwrap());
        compact.add_setter(&zoom, "visible", Some(&false.to_value()));
        compact.add_setter(&window.split_view(), "collapsed", Some(&true.to_value()));
        compact.add_setter(&navigation, "margin-bottom", Some(&94_i32.to_value()));
        AdwApplicationWindowExt::add_breakpoint(window, compact);
        let narrow =
            adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 750sp").unwrap());
        narrow.add_setter(&zoom, "visible", Some(&false.to_value()));
        narrow.add_setter(&window.split_view(), "collapsed", Some(&true.to_value()));
        narrow.add_setter(&navigation, "margin-bottom", Some(&84_i32.to_value()));
        narrow.add_setter(
            &dock,
            "css-classes",
            Some(&["ola-dock", "compact"].to_value()),
        );
        narrow.add_setter(
            &window.main_header().headerbar(),
            "css-classes",
            Some(&["ola-header", "compact"].to_value()),
        );
        AdwApplicationWindowExt::add_breakpoint(window, narrow);

        Self {
            canvas_container: window.overlays().toast_overlay(),
            menus,
            drawer,
            open_drawer: Cell::new(None),
            previous_view: RefCell::new(None),
            catalog_button,
            drive_button,
            connection_button,
            count,
            candidates,
            placement,
            selection_cursor: selection_cursor(),
            geometry_cursor: gdk::Cursor::from_name("crosshair", None),
            selection_style: Cell::default(),
            geometry_hint: RefCell::new(None),
            page_controls: navigation,
            page_number,
            page_previous,
            page_next,
            page_add,
            zoom_number,
        }
    }

    pub(super) fn refresh_board_controls(&self, canvas: &RnCanvas) {
        let engine = canvas.engine_ref();
        self.page_controls
            .set_visible(engine.document.config.layout != Layout::Infinite);
        let (page, pages) = page_counts(&engine);
        self.page_number
            .set_text(&format!("{} / {pages}", page + 1));
        self.page_previous.set_sensitive(page > 0);
        self.page_next.set_sensitive(page + 1 < pages);
        self.page_add
            .set_sensitive(engine.document.config.layout == Layout::FixedSize);
        self.zoom_number
            .set_label(&format!("{:.0}%", 100. * engine.camera.total_zoom()));
    }

    pub(super) fn update_drive_badge(&self, count: usize) {
        self.count.set_text(&count.to_string());
    }

    pub(super) fn set_connected(&self, connected: bool) {
        if connected {
            self.connection_button.add_css_class("connected");
        } else {
            self.connection_button.remove_css_class("connected");
            self.update_drive_badge(0);
        }
    }

    /// A drawer owns one view. Removing the view also cancels its UI event loop.
    pub(super) fn open(&self, window: &RnAppWindow, kind: Drawer, width: i32, body: &gtk::Box) {
        self.close();
        self.open_drawer.set(Some(kind));
        self.drawer.set_width_request(width);
        self.drawer.append(body);
        self.drawer.set_visible(true);
        self.drawer_button(kind).add_css_class("selected");
        self.tint_drawer_icon(kind, "#ffffff");
        if window.width() >= 980 {
            let margin = width + 24;
            self.canvas_container.set_margin_end(margin);
            if let Some(canvas) = window.active_tab_canvas() {
                self.fit_board_next_to_drawer(&canvas, f64::from(window.width() - margin));
            }
        }
    }

    pub(super) fn close(&self) {
        if let Some(kind) = self.open_drawer.take() {
            self.drawer_button(kind).remove_css_class("selected");
            self.tint_drawer_icon(kind, "#20342d");
            clear(&self.drawer);
            self.drawer.set_visible(false);
            self.canvas_container.set_margin_end(0);
            if let Some(previous) = self.previous_view.take()
                && let Some(canvas) = previous.canvas.upgrade()
            {
                let flags = {
                    let mut engine = canvas.engine_mut();
                    engine.zoom_w_timeout(previous.zoom) | engine.camera_set_offset(previous.offset)
                };
                canvas.emit_handle_widget_flags(flags);
            }
        }
    }

    fn fit_board_next_to_drawer(&self, canvas: &RnCanvas, available_width: f64) {
        let flags = {
            let mut engine = canvas.engine_mut();
            if !engine.document.config.layout.is_fixed_width() {
                return;
            }
            let zoom = engine.camera.total_zoom();
            let fit_zoom = (available_width - 36.) / engine.document.config.format.width();
            if fit_zoom >= zoom {
                return;
            }
            let offset = engine.camera.offset();
            self.previous_view.replace(Some(BoardView {
                canvas: canvas.downgrade(),
                zoom,
                offset,
            }));
            let position = Vector2::new(
                engine.document.x * fit_zoom - 18.,
                offset.y * fit_zoom / zoom,
            );
            engine.zoom_w_timeout(fit_zoom) | engine.camera_set_offset(position)
        };
        canvas.emit_handle_widget_flags(flags);
    }

    fn tint_drawer_icon(&self, kind: Drawer, color: &str) {
        let name = match kind {
            Drawer::Catalog => "components",
            Drawer::Drive => "folder",
        };
        if let Some(image) = self
            .drawer_button(kind)
            .child()
            .and_then(|content| content.first_child())
            .and_downcast::<gtk::Image>()
        {
            set_icon(&image, name, 23, color);
        }
    }

    pub(super) fn close_kind(&self, kind: Drawer) -> bool {
        if self.open_drawer.get() == Some(kind) {
            self.close();
            true
        } else {
            false
        }
    }

    fn drawer_button(&self, kind: Drawer) -> &gtk::Button {
        match kind {
            Drawer::Catalog => &self.catalog_button,
            Drawer::Drive => &self.drive_button,
        }
    }

    pub(super) fn candidates(&self) -> &gtk::Box {
        &self.candidates
    }

    pub(super) fn open_paper(&self) {
        self.menus.open_paper();
    }

    pub(super) fn clear_candidates(&self) {
        let _ = self.placement.take();
        clear(&self.candidates);
        self.candidates.set_visible(false);
    }

    fn begin_geometry(&self, window: &RnAppWindow) {
        let Some(canvas) = window.active_tab_canvas() else {
            return;
        };
        self.clear_candidates();
        window.set_pen_style(PenStyle::Selector);
        let config = window.engine_config();
        {
            let mut config = config.write();
            let style = &mut config.pens_config.selector_config.style;
            if *style != SelectorStyle::Geometry {
                self.selection_style.set(*style);
                *style = SelectorStyle::Geometry;
            }
        }
        let flags = canvas.engine_mut().deselect_all_strokes();
        canvas.emit_handle_widget_flags(
            flags
                | WidgetFlags {
                    redraw: true,
                    ..Default::default()
                },
        );
        window.overlays().dispatch_toast_text_singleton(
            "用笔框住一个图形",
            Some(Duration::from_secs(2)),
            &mut self.geometry_hint.borrow_mut(),
        );
        canvas.grab_focus();
    }

    fn restore_selection_style(&self, window: &RnAppWindow) {
        let config = window.engine_config();
        let mut config = config.write();
        let style = &mut config.pens_config.selector_config.style;
        if *style == SelectorStyle::Geometry {
            *style = self.selection_style.get();
        }
    }

    pub(super) fn update_geometry_tool(
        &self,
        window: &RnAppWindow,
        canvas: &RnCanvas,
        flags: &WidgetFlags,
    ) {
        let framing = window
            .engine_config()
            .read()
            .pens_config
            .selector_config
            .style
            == SelectorStyle::Geometry;
        let engine = canvas.engine_ref();
        let selecting = engine.current_pen_style_w_override() == PenStyle::Selector;
        let fitted =
            flags.store_modified && flags.deselect_color_setters && !engine.nothing_selected();
        drop(engine);
        if framing && (!selecting || fitted) {
            self.restore_selection_style(window);
        }
        let active = framing && selecting && !fitted;
        let picker = window.overlays().penpicker();
        let fit = picker.geometry_button();
        if active != fit.has_css_class("suggested-action") {
            if active {
                fit.add_css_class("suggested-action");
                picker.selector_toggle().add_css_class("ola-fitting");
            } else {
                fit.remove_css_class("suggested-action");
                picker.selector_toggle().remove_css_class("ola-fitting");
                if let Some(hint) = self.geometry_hint.borrow_mut().take() {
                    hint.dismiss();
                }
                if self.placement.placement.borrow().is_none() {
                    self.clear_candidates();
                }
            }
        }
        let cursor = if active {
            self.geometry_cursor.as_ref()
        } else if selecting {
            self.selection_cursor.as_ref()
        } else {
            None
        };
        canvas.set_classroom_cursor(cursor);
    }

    pub(super) fn start_placement(&self, window: &RnAppWindow, key: &'static str, name: &str) {
        self.clear_candidates();
        let Some(canvas) = window.active_tab_canvas() else {
            return;
        };
        let strokes = {
            let engine = canvas.engine_ref();
            engine.prepare_classroom_component(key, classroom::component_width(&engine))
        };
        let strokes = match strokes {
            Ok(strokes) => strokes,
            Err(error) => {
                window.overlays().dispatch_toast_error(&error.to_string());
                return;
            }
        };
        let flags = canvas.engine_mut().deselect_all_strokes();
        canvas.emit_handle_widget_flags(flags);
        self.placement.set(strokes);
        self.candidates.append(&label(name, "ola-placement-name"));
        self.candidates.append(&label("点击画布放置", "ola-muted"));
        let cancel = gtk::Button::with_label("取消");
        cancel.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| if let Some(chrome) = classroom::chrome(&window) {
                chrome.clear_candidates();
            }
        ));
        self.candidates.append(&cancel);
        self.candidates.set_visible(true);
    }

    pub(super) fn update_placement_preview(&self, canvas: &RnCanvas, x: f64, y: f64) {
        self.placement.move_to(canvas, x, y);
    }

    pub(super) fn hide_placement_preview(&self) {
        self.placement.preview.set_visible(false);
    }

    pub(super) fn cancel_placement(&self) {
        if self.placement.placement.borrow().is_some() {
            self.clear_candidates();
        }
    }

    pub(super) fn take_placement(&self) -> Option<Vec<ShapeStroke>> {
        self.placement.take()
    }

    pub(super) fn cancel_choices(&self) -> glib::Propagation {
        if self.candidates.is_visible() {
            self.clear_candidates();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    }
}

pub(super) fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn header(window: &RnAppWindow) -> (gtk::Button, gtk::Button, gtk::Button, gtk::Label) {
    let main_header = window.main_header();
    let header = main_header.headerbar();
    main_header.hide_native_quick_actions();
    header.add_css_class("ola-header");
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    // The empty title widget keeps the middle of the native header available for dragging.
    header.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));

    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    brand.add_css_class("ola-brand");
    brand.set_limit_events(true);
    let mark = gtk::Image::from_resource("/com/github/flxzt/rnote/icons/scalable/apps/rnote.svg");
    mark.set_pixel_size(39);
    brand.append(&mark);
    brand.append(&label("欧拉白板", "ola-brand-name"));
    brand.append(&document_menu(window));
    header.pack_start(&brand);

    let right = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    right.add_css_class("ola-header-actions");
    right.set_limit_events(true);
    let connection = gtk::Button::new();
    connection.add_css_class("ola-network");
    let state = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    let lamp = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    lamp.add_css_class("ola-lamp");
    lamp.set_valign(gtk::Align::Center);
    state.append(&lamp);
    state.append(&gtk::Label::new(Some("课堂连接")));
    connection.set_child(Some(&state));
    connection.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| classroom_login::show_connection(&window)
    ));
    right.append(&connection);

    let drive = gtk::Button::new();
    drive.add_css_class("ola-library");
    let drive_content = labeled_icon("folder", "资料库");
    let count = label("0", "ola-library-count");
    count.set_valign(gtk::Align::Center);
    drive_content.append(&count);
    drive.set_child(Some(&drive_content));
    drive.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| if !classroom::chrome(&window)
            .is_some_and(|chrome| chrome.close_kind(Drawer::Drive))
        {
            classroom_cloud::show_drive(&window);
        }
    ));
    right.append(&drive);

    let catalog = gtk::Button::new();
    catalog.add_css_class("ola-catalog-button");
    catalog.set_child(Some(&labeled_icon("components", "组件库")));
    catalog.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| classroom::show_catalog(&window)
    ));
    right.append(&catalog);

    let fullscreen = icon_button("fullscreen", "进入全屏", 23);
    fullscreen.set_action_name(Some("win.fullscreen"));
    fullscreen.update_property(&[gtk::accessible::Property::Label("进入全屏")]);
    window.connect_fullscreened_notify(glib::clone!(
        #[weak]
        fullscreen,
        move |window| {
            let (symbol, hint) = if window.is_fullscreen() {
                ("restore", "退出全屏")
            } else {
                ("fullscreen", "进入全屏")
            };
            fullscreen.set_child(Some(&icon(symbol, 23)));
            fullscreen.set_tooltip_text(Some(hint));
            fullscreen.update_property(&[gtk::accessible::Property::Label(hint)]);
        }
    ));
    right.append(&fullscreen);
    header.pack_end(&right);

    (connection, drive, catalog, count)
}

fn document_menu(window: &RnAppWindow) -> gtk::MenuButton {
    let menu = gtk::MenuButton::new();
    menu.set_tooltip_text(Some("板书文件"));
    menu.add_css_class("ola-document");
    let entry = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let name = gtk::Label::new(Some("随堂板书"));
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.set_max_width_chars(24);
    entry.append(&name);
    entry.append(&icon("menu", 15));
    menu.set_child(Some(&entry));

    window
        .main_header()
        .main_title()
        .bind_property("title", &name, "label")
        .transform_to(|_, text: String| {
            let title = text.strip_prefix("欧拉白板 · ").unwrap_or(&text);
            Some(
                if title == "New Document" {
                    "随堂板书"
                } else {
                    title
                }
                .to_owned(),
            )
        })
        .sync_create()
        .build();

    let cloud_save = gio::SimpleAction::new("ola-save-to-cloud", None);
    cloud_save.connect_activate(glib::clone!(
        #[weak]
        window,
        move |_, _| classroom_cloud::show_board_save(&window)
    ));
    window.add_action(&cloud_save);

    let popup = gtk::Popover::new();
    popup.add_css_class("ola-document-popover");
    let card = gtk::Box::new(gtk::Orientation::Vertical, 9);
    card.add_css_class("ola-document-menu");
    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = label("板书文件", "ola-document-heading");
    title.set_hexpand(true);
    title.set_xalign(0.);
    heading.append(&title);
    let close = icon_button("x", "关闭板书菜单", 16);
    close.connect_clicked(glib::clone!(
        #[weak]
        popup,
        move |_| popup.popdown()
    ));
    heading.append(&close);
    card.append(&heading);

    let actions = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    for (index, (text, action)) in [
        ("保存板书", "win.save-doc"),
        ("另存到云盘", "win.ola-save-to-cloud"),
        ("新建板书", "win.new-doc"),
        ("打开板书…", "win.open-doc"),
        ("另存为…", "win.save-doc-as"),
        ("按宽度适应", "win.zoom-fit-width"),
    ]
    .into_iter()
    .enumerate()
    {
        let button = gtk::Button::with_label(text);
        button.add_css_class("ola-document-action");
        if index == 0 {
            button.add_css_class("ola-primary");
        }
        button.connect_clicked(glib::clone!(
            #[weak]
            popup,
            #[weak]
            window,
            move |_| {
                popup.popdown();
                let _ = gtk::prelude::WidgetExt::activate_action(&window, action, None);
            }
        ));
        actions.attach(&button, index as i32 % 2, index as i32 / 2, 1, 1);
    }
    card.append(&actions);
    popup.set_child(Some(&card));
    menu.set_popover(Some(&popup));
    menu
}

fn decorate_tool(button: &impl IsA<gtk::Button>, symbol: &'static str, title: &str) {
    let button = button.as_ref();
    let art = gtk::Image::new();
    art.set_pixel_size(23);
    art.set_halign(gtk::Align::Center);
    art.set_valign(gtk::Align::Center);
    button.set_child(Some(&art));
    let refresh_icon = move |button: &gtk::Button, art: &gtk::Image| {
        let state = button.state_flags();
        let color = if state.contains(gtk::StateFlags::INSENSITIVE) {
            "#a7b2a8"
        } else if (state.contains(gtk::StateFlags::CHECKED) && !button.has_css_class("ola-fitting"))
            || button.has_css_class("suggested-action")
            || button.has_css_class("ola-tool-current")
        {
            "#ffffff"
        } else if symbol == "shape" {
            "#126650"
        } else {
            "#20342d"
        };
        set_icon(art, symbol, 23, color);
    };
    refresh_icon(button, &art);
    button.connect_state_flags_changed(glib::clone!(
        #[weak]
        art,
        move |button, _| refresh_icon(button, &art)
    ));
    button.connect_css_classes_notify(glib::clone!(
        #[weak]
        art,
        move |button| refresh_icon(button, &art)
    ));
    button.add_css_class("ola-tool");
    button.set_tooltip_text(Some(title));
    button.update_property(&[gtk::accessible::Property::Label(title)]);
    button.set_hexpand(false);
}

fn detach(widget: &impl IsA<gtk::Widget>) {
    if let Some(parent) = widget.parent() {
        if let Ok(parent) = parent.downcast::<gtk::Box>() {
            parent.remove(widget);
        } else {
            widget.unparent();
        }
    }
}

fn tools(window: &RnAppWindow) -> (gtk::Box, std::rc::Rc<DockMenus>) {
    let overlays = window.overlays();
    let picker = overlays.penpicker();
    let group = picker.toolbox();
    detach(&group);
    group.set_size_request(-1, -1);
    group.set_homogeneous(false);
    group.set_spacing(2);

    let selection = picker.selector_toggle();
    let brush = picker.brush_toggle();
    let eraser = picker.eraser_toggle();
    let fit = picker.geometry_button();
    decorate_tool(&selection, "cursor", "选择");
    decorate_tool(&brush, "pen", "画笔");
    decorate_tool(&eraser, "eraser", "橡皮");
    decorate_tool(&fit, "shape", "框选转几何图");
    group.reorder_child_after(&selection, None::<&gtk::Widget>);
    group.reorder_child_after(&brush, Some(&selection));
    let menus = DockMenus::new(window);
    fit.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| if let Some(chrome) = classroom::chrome(&window) {
            chrome.begin_geometry(&window);
        }
    ));
    selection.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| if let Some(chrome) = classroom::chrome(&window)
            && let Some(canvas) = window.active_tab_canvas()
        {
            chrome.restore_selection_style(&window);
            chrome.update_geometry_tool(&window, &canvas, &WidgetFlags::default());
            canvas.queue_draw();
        }
    ));
    menus.bind(&selection, Page::Select);
    menus.bind(&brush, Page::Brush);
    menus.bind(&eraser, Page::Eraser);
    let color = super::classroom_tools::ink_button(window);
    menus.bind(&color, Page::Color);
    group.insert_child_after(&color, Some(&brush));
    for secondary in [
        picker.shaper_toggle(),
        picker.typewriter_toggle(),
        picker.tools_toggle(),
    ] {
        secondary.set_visible(false);
    }
    let more = gtk::Button::new();
    decorate_tool(&more, "more", "更多");
    more.set_widget_name("ola-more-trigger");
    menus.bind(&more, Page::More);
    window.connect_notify_local(
        Some("pen-style"),
        glib::clone!(
            #[weak]
            more,
            move |window, _| {
                if matches!(
                    window.pen_style(),
                    PenStyle::Shaper | PenStyle::Typewriter | PenStyle::Tools
                ) {
                    more.add_css_class("ola-tool-current");
                } else {
                    more.remove_css_class("ola-tool-current");
                }
            }
        ),
    );

    let dock = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    dock.add_css_class("ola-dock");
    dock.append(&group);
    dock.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    detach(&fit);
    dock.append(&fit);
    dock.append(&more);
    dock.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    for (button, name, title) in [
        (picker.undo_button(), "undo", "撤销"),
        (picker.redo_button(), "redo", "重做"),
    ] {
        detach(&button);
        decorate_tool(&button, name, title);
        dock.append(&button);
    }
    dock.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    let exit = icon_button("exit", "退出白板", 23);
    exit.set_widget_name("ola-exit-trigger");
    exit.add_css_class("ola-tool");
    exit.update_property(&[gtk::accessible::Property::Label("退出白板")]);
    exit.set_action_name(Some("app.quit"));
    dock.append(&exit);
    picker.set_visible(false);
    overlays.sidebar_box().set_visible(false);
    overlays.colorpicker().set_visible(false);
    (dock, menus)
}

fn page_counts(engine: &Engine) -> (i32, i32) {
    let doc = &engine.document;
    let height = doc.config.format.height().max(1.);
    let total = (doc.height / height).ceil().max(1.) as i32;
    let current =
        ((engine.camera.viewport().mins.y - doc.y + height * 0.2) / height).floor() as i32;
    (current.clamp(0, total - 1), total)
}

pub(super) fn clear_current_page(window: &RnAppWindow) {
    let Some(canvas) = window.active_tab_canvas() else {
        return;
    };
    let flags = {
        let mut engine = canvas.engine_mut();
        let (current, _) = page_counts(&engine);
        rnote_engine::classroom_document::clear_page_content(&mut engine, current)
    };
    canvas.emit_handle_widget_flags(flags);
}

fn move_page(window: &RnAppWindow, direction: i32) {
    let Some(canvas) = window.active_tab_canvas() else {
        return;
    };
    let flags = {
        let mut engine = canvas.engine_mut();
        let (current, total) = page_counts(&engine);
        let page = (current + direction).clamp(0, total - 1);
        page_to(&mut engine, page)
    };
    canvas.emit_handle_widget_flags(flags);
}

fn add_page(window: &RnAppWindow) {
    let Some(canvas) = window.active_tab_canvas() else {
        return;
    };
    let flags = {
        let mut engine = canvas.engine_mut();
        let (_, count) = page_counts(&engine);
        engine.doc_add_page_fixed_size() | page_to(&mut engine, count)
    };
    canvas.emit_handle_widget_flags(flags);
}

fn page_to(engine: &mut Engine, page: i32) -> rnote_engine::WidgetFlags {
    let page_y = engine.document.y + f64::from(page) * engine.document.config.format.height();
    let y = page_y * engine.camera.total_zoom() - 8.;
    engine.camera_set_offset(Vector2::new(engine.camera.offset().x, y))
}
