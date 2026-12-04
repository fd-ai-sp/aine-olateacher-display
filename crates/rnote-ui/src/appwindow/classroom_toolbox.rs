use super::{
    classroom,
    classroom_chrome::{Drawer, icon, icon_button, label, labeled_icon, set_icon},
    classroom_cloud, classroom_login,
};
use crate::RnAppWindow;
use adw::prelude::*;
use gtk4::{self as gtk, gdk, gio, glib};
use std::{cell::Cell, rc::Rc};

const POSITION_KEY: &str = "classroom-toolbox-position";
const SIZE_KEY: &str = "classroom-large-controls";
const EDGE: i32 = 16;
const GAP: i32 = 12;
const DRAG_THRESHOLD: f64 = 9.;

#[derive(Clone, Copy, Debug)]
struct Anchor {
    left: bool,
    height: f64,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    origin: (f64, f64),
    current: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
struct Space {
    right: i32,
    bottom: i32,
    width: i32,
    height: i32,
}

impl Space {
    fn max_x(self) -> i32 {
        (self.right - self.width - EDGE).max(EDGE)
    }

    fn max_y(self) -> i32 {
        (self.bottom - self.height).max(EDGE)
    }

    fn on_left(self, x: i32) -> bool {
        x - EDGE <= (self.max_x() - EDGE) / 2
    }

    fn handle(self, anchor: Anchor, drag: Option<(f64, f64)>) -> gdk::Rectangle {
        let (x, y) = drag.map_or_else(
            || {
                let x = if anchor.left { EDGE } else { self.max_x() };
                let y = EDGE + ((self.max_y() - EDGE) as f64 * anchor.height).round() as i32;
                (x, y)
            },
            |(x, y)| {
                (
                    (x.round() as i32).clamp(EDGE, self.max_x()),
                    (y.round() as i32).clamp(EDGE, self.max_y()),
                )
            },
        );
        gdk::Rectangle::new(x, y, self.width, self.height)
    }
}

#[derive(Debug)]
pub(super) struct Toolbox {
    overlay: gtk::Overlay,
    dock: gtk::Box,
    pages: gtk::Box,
    handle: gtk::Button,
    handle_icon: gtk::Image,
    handle_text: gtk::Label,
    panel: gtk::ScrolledWindow,
    connection: gtk::Button,
    connection_status: gtk::Label,
    drive: gtk::Button,
    catalog: gtk::Button,
    count: gtk::Label,
    settings: Option<gio::Settings>,
    anchor: Cell<Anchor>,
    drag: Cell<Option<Drag>>,
    drawer_width: Cell<i32>,
    arrow: Cell<Option<(bool, bool)>>,
}

impl Toolbox {
    pub(super) fn mount(window: &RnAppWindow, dock: &gtk::Box, pages: &gtk::Box) -> Rc<Self> {
        let overlay = window.overlays().toolbar_overlay();
        let settings = window.app().app_settings();
        let (left, height) = settings
            .as_ref()
            .and_then(|settings| settings.value(POSITION_KEY).get::<(bool, f64)>())
            .unwrap_or((false, 0.94));
        let height = if height.is_finite() {
            height.clamp(0., 1.)
        } else {
            0.94
        };
        let large = settings
            .as_ref()
            .is_some_and(|settings| settings.boolean(SIZE_KEY));

        let handle = gtk::Button::new();
        handle.set_widget_name("ola-toolbox-handle");
        handle.add_css_class("ola-toolbox-handle");
        handle.set_cursor_from_name(Some("grab"));
        let grip = gtk::Box::new(gtk::Orientation::Vertical, 4);
        grip.set_halign(gtk::Align::Center);
        let handle_icon = icon("left", 22);
        let handle_text = gtk::Label::new(None);
        grip.append(&handle_icon);
        grip.append(&handle_text);
        handle.set_child(Some(&grip));

        let panel = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        panel.set_widget_name("ola-toolbox-panel");
        panel.add_css_class("ola-toolbox-panel");
        panel.set_limit_events(true);
        panel.set_visible(false);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card.add_css_class("ola-toolbox-card");
        panel.set_child(Some(&card));

        let connection = gtk::Button::new();
        connection.add_css_class("ola-network");
        let connection_content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let connection_icon = icon("monitor", 23);
        connection_icon.set_valign(gtk::Align::Center);
        connection_content.append(&connection_icon);
        let details = gtk::Box::new(gtk::Orientation::Vertical, 1);
        let connection_title = gtk::Label::new(Some("课堂连接"));
        connection_title.set_xalign(0.);
        details.append(&connection_title);
        let connection_status = label("未连接", "ola-toolbox-status");
        connection_status.set_xalign(0.);
        details.append(&connection_status);
        connection_content.append(&details);
        connection.set_child(Some(&connection_content));

        let drive = gtk::Button::new();
        let drive_content = labeled_icon("folder", "资料库");
        let count = label("0", "ola-library-count");
        count.set_valign(gtk::Align::Center);
        count.set_visible(false);
        drive_content.append(&count);
        drive.set_child(Some(&drive_content));
        let catalog = gtk::Button::new();
        catalog.set_child(Some(&labeled_icon("components", "组件库")));

        let toolbox = Rc::new(Self {
            overlay,
            dock: dock.clone(),
            pages: pages.clone(),
            handle,
            handle_icon,
            handle_text,
            panel,
            connection,
            connection_status,
            drive,
            catalog,
            count,
            settings,
            anchor: Cell::new(Anchor { left, height }),
            drag: Cell::new(None),
            drawer_width: Cell::new(0),
            arrow: Cell::new(None),
        });
        toolbox.populate(window, &card, large);
        toolbox.set_size(large);
        toolbox.refresh_handle(left);
        toolbox.overlay.add_overlay(&toolbox.panel);
        toolbox.overlay.add_overlay(&toolbox.handle);
        toolbox.bind_interactions(window);
        toolbox
    }

    fn populate(self: &Rc<Self>, window: &RnAppWindow, card: &gtk::Box, large: bool) {
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = label("随堂板书", "ola-toolbox-title");
        name.set_xalign(0.);
        name.set_hexpand(true);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        window
            .main_header()
            .main_title()
            .bind_property("title", &name, "label")
            .transform_to(|_, text: String| {
                let name = text.strip_prefix("欧拉白板 · ").unwrap_or(&text);
                Some(match name {
                    "New Document" | "新建文档" => "随堂板书".to_owned(),
                    name => name.to_owned(),
                })
            })
            .sync_create()
            .build();
        heading.append(&name);
        let close = icon_button("x", "收起工具箱", 19);
        close.add_css_class("ola-toolbox-close");
        close.connect_clicked(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |_| toolbox.set_expanded(false, true)
        ));
        heading.append(&close);
        card.append(&heading);

        let shortcuts = action_grid();
        shortcuts.add_css_class("ola-toolbox-shortcuts");
        shortcuts.attach(&self.connection, 0, 0, 2, 1);
        shortcuts.attach(&self.drive, 0, 1, 1, 1);
        shortcuts.attach(&self.catalog, 1, 1, 1, 1);
        for (button, action) in [
            (
                &self.connection,
                classroom_login::show_connection as fn(&RnAppWindow),
            ),
            (&self.drive, open_drive),
            (&self.catalog, classroom::show_catalog),
        ] {
            button.connect_clicked(glib::clone!(
                #[weak(rename_to = toolbox)]
                self,
                #[weak]
                window,
                move |_| {
                    toolbox.set_expanded(false, true);
                    action(&window);
                }
            ));
        }
        card.append(&shortcuts);

        let cloud_save = gio::SimpleAction::new("ola-save-to-cloud", None);
        cloud_save.connect_activate(glib::clone!(
            #[weak]
            window,
            move |_, _| {
                classroom_cloud::show_board_save(&window);
            }
        ));
        window.add_action(&cloud_save);
        let file_heading = label("板书文件", "ola-toolbox-section");
        file_heading.set_xalign(0.);
        card.append(&file_heading);
        let files = action_grid();
        files.add_css_class("ola-toolbox-files");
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
            if index == 0 {
                button.add_css_class("ola-primary");
            }
            button.connect_clicked(glib::clone!(
                #[weak(rename_to = toolbox)]
                self,
                #[weak]
                window,
                move |_| {
                    toolbox.set_expanded(false, true);
                    let _ = gtk::prelude::WidgetExt::activate_action(&window, action, None);
                }
            ));
            files.attach(&button, index as i32 % 2, index as i32 / 2, 1, 1);
        }
        card.append(&files);

        let size_heading = label("触屏尺寸", "ola-toolbox-section");
        size_heading.set_xalign(0.);
        card.append(&size_heading);
        let sizes = action_grid();
        sizes.add_css_class("ola-toolbox-sizes");
        let standard = gtk::ToggleButton::with_label("43 寸");
        let wide = gtk::ToggleButton::with_label("56 寸");
        wide.set_group(Some(&standard));
        if large {
            wide.set_active(true);
        } else {
            standard.set_active(true);
        }
        for (index, button) in [standard, wide].into_iter().enumerate() {
            let large = index == 1;
            button.connect_toggled(glib::clone!(
                #[weak(rename_to = toolbox)]
                self,
                move |button| {
                    if button.is_active() {
                        toolbox.set_size(large);
                        if let Some(settings) = &toolbox.settings
                            && let Err(error) = settings.set_boolean(SIZE_KEY, large)
                        {
                            tracing::warn!(%error, "Unable to remember whiteboard control size");
                        }
                        tracing::info!(
                            inches = if large { 56 } else { 43 },
                            "Whiteboard control size changed"
                        );
                    }
                }
            ));
            sizes.attach(&button, index as i32, 0, 1, 1);
        }
        card.append(&sizes);
    }

    fn bind_interactions(self: &Rc<Self>, window: &RnAppWindow) {
        self.handle.connect_clicked(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |_| {
                toolbox.set_expanded(!toolbox.panel.is_visible(), false);
            }
        ));
        self.overlay.connect_get_child_position(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            #[upgrade_or]
            None,
            move |_, child| {
                if child != toolbox.handle.upcast_ref::<gtk::Widget>()
                    && child != toolbox.panel.upcast_ref::<gtk::Widget>()
                {
                    return None;
                }
                let space = toolbox.space();
                let handle = toolbox.handle_rect(space);
                if child == toolbox.handle.upcast_ref::<gtk::Widget>() {
                    Some(handle)
                } else {
                    Some(toolbox.panel_rect(space, handle))
                }
            }
        ));

        // Measure offsets on the stationary overlay so moving the grip cannot shift the drag origin.
        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        drag.connect_drag_begin(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |gesture, x, y| {
                if toolbox.hit(&toolbox.handle, x, y) {
                    let rect = toolbox.handle_rect(toolbox.space());
                    toolbox.drag.set(Some(Drag {
                        origin: (f64::from(rect.x()), f64::from(rect.y())),
                        current: None,
                    }));
                } else {
                    gesture.set_state(gtk::EventSequenceState::Denied);
                }
            }
        ));
        drag.connect_drag_update(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |gesture, dx, dy| {
                let Some(mut drag) = toolbox.drag.get() else {
                    return;
                };
                if drag.current.is_none() && dx.hypot(dy) < DRAG_THRESHOLD {
                    return;
                }
                gesture.set_state(gtk::EventSequenceState::Claimed);
                drag.current = Some((drag.origin.0 + dx, drag.origin.1 + dy));
                toolbox.drag.set(Some(drag));
                let space = toolbox.space();
                toolbox.refresh_handle(space.on_left(toolbox.handle_rect(space).x()));
                toolbox.overlay.queue_allocate();
            }
        ));
        drag.connect_drag_end(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |_, dx, dy| {
                toolbox.finish_drag(dx, dy);
            }
        ));
        drag.connect_cancel(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |_, _| {
                if toolbox
                    .drag
                    .take()
                    .is_some_and(|drag| drag.current.is_some())
                {
                    toolbox.refresh_handle(toolbox.anchor.get().left);
                    toolbox.overlay.queue_allocate();
                }
            }
        ));
        self.overlay.add_controller(drag);

        let outside = gtk::GestureClick::new();
        outside.set_button(0);
        outside.set_propagation_phase(gtk::PropagationPhase::Capture);
        outside.connect_pressed(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            move |_, _, x, y| {
                if toolbox.panel.is_visible()
                    && !toolbox.hit(&toolbox.handle, x, y)
                    && !toolbox.hit(&toolbox.panel, x, y)
                {
                    toolbox.set_expanded(false, false);
                }
            }
        ));
        self.overlay.add_controller(outside);
        let escape = gtk::EventControllerKey::new();
        escape.set_propagation_phase(gtk::PropagationPhase::Capture);
        escape.connect_key_pressed(glib::clone!(
            #[weak(rename_to = toolbox)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                if key == gdk::Key::Escape && toolbox.panel.is_visible() {
                    toolbox.set_expanded(false, true);
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }
        ));
        window.add_controller(escape);
    }

    fn hit(&self, widget: &impl IsA<gtk::Widget>, x: f64, y: f64) -> bool {
        let widget = widget.as_ref();
        self.overlay
            .pick(x, y, gtk::PickFlags::DEFAULT)
            .is_some_and(|picked| picked == *widget || picked.is_ancestor(widget))
    }

    fn finish_drag(&self, dx: f64, dy: f64) {
        if let Some(drag) = self.drag.take().filter(|drag| drag.current.is_some()) {
            let space = self.space();
            let handle = space.handle(
                self.anchor.get(),
                Some((drag.origin.0 + dx, drag.origin.1 + dy)),
            );
            let left = space.on_left(handle.x());
            let height = f64::from(handle.y() - EDGE) / f64::from((space.max_y() - EDGE).max(1));
            self.anchor.set(Anchor { left, height });
            if let Some(settings) = &self.settings
                && let Err(error) = settings.set_value(POSITION_KEY, &(left, height).to_variant())
            {
                tracing::warn!(%error, "Unable to remember whiteboard toolbox position");
            }
            self.refresh_handle(left);
            self.overlay.queue_allocate();
        }
    }

    fn space(&self) -> Space {
        let large = self.overlay.has_css_class("ola-large-screen");
        let (width, height) = if large { (72, 88) } else { (64, 76) };
        let toolbar_top = |widget: &gtk::Box| {
            widget
                .compute_bounds(&self.overlay)
                .filter(|bounds| bounds.height() > 0.)
                .map_or_else(
                    || self.overlay.height() - widget.measure(gtk::Orientation::Vertical, -1).1,
                    |bounds| bounds.y().round() as i32,
                )
        };
        Space {
            right: self.overlay.width() - self.drawer_width.get(),
            bottom: toolbar_top(&self.dock).min(toolbar_top(&self.pages)) - GAP,
            width,
            height,
        }
    }

    fn handle_rect(&self, space: Space) -> gdk::Rectangle {
        space.handle(
            self.anchor.get(),
            self.drag.get().and_then(|drag| drag.current),
        )
    }

    fn panel_rect(&self, space: Space, handle: gdk::Rectangle) -> gdk::Rectangle {
        let left = space.on_left(handle.x());
        let available = if left {
            space.right - handle.x() - handle.width() - GAP - EDGE
        } else {
            handle.x() - GAP - EDGE
        };
        let preferred = if self.overlay.has_css_class("ola-large-screen") {
            350
        } else {
            328
        };
        let width = available.clamp(1, preferred);
        let height = self
            .panel
            .measure(gtk::Orientation::Vertical, width)
            .1
            .clamp(1, (space.bottom - EDGE).max(1));
        let x = if left {
            handle.x() + handle.width() + GAP
        } else {
            handle.x() - GAP - width
        };
        let y =
            (handle.y() + handle.height() - height).clamp(EDGE, (space.bottom - height).max(EDGE));
        gdk::Rectangle::new(x, y, width, height)
    }

    fn set_size(&self, large: bool) {
        if large {
            self.overlay.add_css_class("ola-large-screen");
        } else {
            self.overlay.remove_css_class("ola-large-screen");
        }
        self.overlay.queue_allocate();
    }

    fn set_expanded(&self, expanded: bool, focus_handle: bool) {
        self.panel.set_visible(expanded);
        let space = self.space();
        self.refresh_handle(space.on_left(self.handle_rect(space).x()));
        self.overlay.queue_allocate();
        if focus_handle {
            self.handle.grab_focus();
        }
    }

    fn refresh_handle(&self, left: bool) {
        let expanded = self.panel.is_visible();
        if self.arrow.replace(Some((left, expanded))) == Some((left, expanded)) {
            return;
        }
        let icon = if left != expanded { "right" } else { "left" };
        set_icon(&self.handle_icon, icon, 22, "#ffffff");
        self.handle_text
            .set_label(if expanded { "收起" } else { "菜单" });
        self.handle.set_tooltip_text(Some(if expanded {
            "收起工具箱"
        } else {
            "展开工具箱，可拖动换边"
        }));
        self.handle
            .update_state(&[gtk::accessible::State::Expanded(Some(expanded))]);
    }

    pub(super) fn set_connected(&self, connected: bool) {
        self.connection_status
            .set_label(if connected { "已连接" } else { "未连接" });
        if connected {
            self.connection.add_css_class("connected");
        } else {
            self.connection.remove_css_class("connected");
            self.set_drive_count(0);
        }
    }

    pub(super) fn set_drive_count(&self, count: usize) {
        self.count.set_text(&count.to_string());
        self.count.set_visible(count != 0);
    }

    pub(super) fn set_drawer(&self, drawer: Drawer, width: i32) {
        let button = match drawer {
            Drawer::Catalog => &self.catalog,
            Drawer::Drive => &self.drive,
        };
        if width > 0 {
            button.add_css_class("selected");
        } else {
            button.remove_css_class("selected");
        }
        self.drawer_width.set(width);
        self.overlay.queue_allocate();
    }
}

fn action_grid() -> gtk::Grid {
    gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(8)
        .row_spacing(8)
        .build()
}

fn open_drive(window: &RnAppWindow) {
    if !classroom::chrome(window).is_some_and(|chrome| chrome.close_kind(Drawer::Drive)) {
        classroom_cloud::show_drive(window);
    }
}
