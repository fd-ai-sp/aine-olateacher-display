// Modules
mod appactions;

// Imports
use crate::dialogs;
use crate::{
    RnAppMenu, RnAppWindow, RnCanvas, RnCanvasMenu, RnCanvasWrapper, RnColorPicker, RnIconPicker,
    RnMainHeader, RnOverlays, RnPenPicker, RnPensSideBar, RnSettingsPanel, RnSidebar,
    RnStrokeContentPreview, RnStrokeWidthPicker, RnUnitEntry, RnWorkspaceBrowser,
    colorpicker::RnColorPad, colorpicker::RnColorSetter, config, penssidebar::RnBrushPage,
    penssidebar::RnEraserPage, penssidebar::RnSelectorPage, penssidebar::RnShaperPage,
    penssidebar::RnToolsPage, penssidebar::RnTypewriterPage, settingspanel::RnPenShortcutRow,
    strokewidthpicker::RnStrokeWidthPreview, strokewidthpicker::RnStrokeWidthSetter,
    strokewidthpicker::StrokeWidthPreviewStyle, workspacebrowser::RnFileRow,
    workspacebrowser::RnWorkspacesBar, workspacebrowser::workspacesbar::RnWorkspaceRow,
};
use adw::subclass::prelude::AdwApplicationImpl;
use gtk4::{WindowGroup, gio, glib, glib::clone, prelude::*, subclass::prelude::*};

mod imp {
    use super::*;

    #[derive(Debug)]
    pub(crate) struct RnApp {
        pub(crate) app_settings: Option<gio::Settings>,
    }

    impl Default for RnApp {
        fn default() -> Self {
            let app_settings = gio::SettingsSchemaSource::default().and_then(|schema_source| {
                Some(gio::Settings::new_full(
                    &schema_source.lookup(config::APP_ID, true)?,
                    None::<&gio::SettingsBackend>,
                    None,
                ))
            });

            Self { app_settings }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RnApp {
        const NAME: &'static str = "RnApp";
        type Type = super::RnApp;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for RnApp {}

    impl ApplicationImpl for RnApp {
        fn startup(&self) {
            let obj = self.obj();
            self.parent_startup();

            self.setup_buildables();
            obj.setup_actions();
            obj.setup_action_accels();
        }

        fn activate(&self) {
            self.parent_activate();

            // Reopen the default board saved by the previous Windows classroom.
            #[cfg(windows)]
            let previous_board = {
                let path = glib::user_data_dir()
                    .join("OlaTeacherDisplay")
                    .join("随堂板书.rnote");
                path.is_file().then(|| gio::File::for_path(&path))
            };
            #[cfg(not(windows))]
            let previous_board = None;
            self.new_appwindow_init_show(previous_board, true);
        }

        fn open(&self, files: &[gio::File], hint: &str) {
            self.parent_open(files, hint);

            let input_file = files.first().cloned();
            if let Some(appwindow) = self
                .obj()
                .active_window()
                .map(|w| w.downcast::<RnAppWindow>().unwrap())
            {
                if let Some(input_file) = input_file {
                    glib::spawn_future_local(clone!(
                        #[weak]
                        appwindow,
                        async move {
                            appwindow.open_file_w_dialogs(input_file, None, true).await;
                        }
                    ));
                }
            } else {
                self.new_appwindow_init_show(input_file, false);
            }
        }
    }

    impl GtkApplicationImpl for RnApp {}

    impl AdwApplicationImpl for RnApp {}

    impl RnApp {
        /// Custom buildable Widgets need to register
        fn setup_buildables(&self) {
            RnAppWindow::static_type();
            RnOverlays::static_type();
            RnCanvasWrapper::static_type();
            RnCanvas::static_type();
            RnColorPicker::static_type();
            RnColorSetter::static_type();
            RnColorPad::static_type();
            RnCanvasMenu::static_type();
            RnSettingsPanel::static_type();
            RnAppMenu::static_type();
            RnMainHeader::static_type();
            RnPensSideBar::static_type();
            RnBrushPage::static_type();
            RnShaperPage::static_type();
            RnEraserPage::static_type();
            RnSelectorPage::static_type();
            RnTypewriterPage::static_type();
            RnToolsPage::static_type();
            RnWorkspaceBrowser::static_type();
            RnWorkspacesBar::static_type();
            RnFileRow::static_type();
            RnWorkspaceRow::static_type();
            RnUnitEntry::static_type();
            RnIconPicker::static_type();
            RnPenShortcutRow::static_type();
            RnStrokeWidthPicker::static_type();
            RnStrokeWidthSetter::static_type();
            RnStrokeWidthPreview::static_type();
            StrokeWidthPreviewStyle::static_type();
            RnStrokeContentPreview::static_type();
            RnSidebar::static_type();
            RnPenPicker::static_type();
        }

        /// Initializes and shows a new app window
        pub(crate) fn new_appwindow_init_show(
            &self,
            input_file: Option<gio::File>,
            allow_starter: bool,
        ) {
            let appwindow = RnAppWindow::new(self.obj().upcast_ref::<gtk4::Application>());
            appwindow.init(true);
            // create a window group for each app window
            // to make modals only impact the current app
            // window.
            // See issue: https://github.com/flxzt/rnote/issues/1461
            let window_group = WindowGroup::new();
            window_group.add_window(&appwindow);

            let starter_canvas = (cfg!(windows) && allow_starter && input_file.is_none())
                .then(|| appwindow.active_tab_canvas())
                .flatten();
            appwindow.present();

            glib::spawn_future_local(clone!(
                #[weak]
                appwindow,
                async move {
                    // Loading in input file in the first tab, if supplied.
                    if let Some(input_file) = input_file {
                        appwindow.open_file_w_dialogs(input_file, None, false).await;
                    }
                    // Draft recovery takes priority over the bundled example.
                    let drafts = crate::utils::find_drafts();
                    if !drafts.is_empty() {
                        dialogs::dialog_recover_drafts(&appwindow, drafts).await;
                    } else if let Some(canvas) = starter_canvas {
                        Self::load_starter_board(&appwindow, &canvas).await;
                    }
                }
            ));
        }

        /// Open the original WebView lesson as one native Rnote page, without a save path.
        async fn load_starter_board(window: &RnAppWindow, canvas: &RnCanvas) {
            use p2d::math::Vector2;
            use rnote_engine::{Camera, engine::EngineSnapshot};

            let bytes = include_bytes!("../../data/classroom/triangle-lesson.rnote");
            let mut snapshot = match EngineSnapshot::load_from_rnote_bytes(bytes.to_vec()).await {
                Ok(snapshot) => snapshot,
                Err(err) => {
                    tracing::error!("Unable to load the classroom starter board: {err:#}");
                    return;
                }
            };
            let Some(wrapper) = window.active_tab_wrapper() else {
                return;
            };
            if wrapper.canvas() != *canvas {
                return;
            }

            let scroller = wrapper.scroller();
            // Presenting a restored window can complete before GTK allocates the canvas.
            for _ in 0..16 {
                if scroller.width() > 0 && scroller.height() > 0 {
                    break;
                }
                glib::timeout_future(std::time::Duration::from_millis(16)).await;
            }
            if window.active_tab_canvas().as_ref() != Some(canvas)
                || !canvas.empty()
                || canvas.unsaved_changes()
            {
                return;
            }
            // Fit above the page controls when the responsive layout stacks them over the dock.
            let width = f64::from(scroller.width());
            let height = f64::from(scroller.height());
            if width > 36. && height > 72. {
                let bottom = if adw::prelude::AdwApplicationWindowExt::current_breakpoint(window)
                    .is_some()
                {
                    128.
                } else {
                    52.
                };
                let paper = snapshot.document.config.format.size();
                let area = Vector2::new(width, (height - bottom).max(1.));
                let zoom = ((area.x - 36.) / paper.x)
                    .min((area.y - 20.) / paper.y)
                    .clamp(Camera::ZOOM_MIN, Camera::ZOOM_DEFAULT);
                snapshot.camera = snapshot
                    .camera
                    .with_size(Vector2::new(width, height))
                    .with_zoom(zoom);
                let _ = snapshot
                    .camera
                    .set_offset((paper * zoom - area) * 0.5, &snapshot.document);
            }
            let flags = {
                let mut engine = canvas.engine_mut();
                engine.load_snapshot(snapshot)
                    | engine.set_scale_factor(canvas.scale_factor() as f64)
            };
            canvas.set_empty(false);
            canvas.emit_handle_widget_flags(flags);
        }

        pub(crate) fn new_appwindow_init_return_tab(&self) -> adw::TabView {
            let appwindow = RnAppWindow::new(self.obj().upcast_ref::<gtk4::Application>());
            appwindow.init(false);

            // create a window group for each app window
            // to make modals only impact the current app
            // window.
            // See issue: https://github.com/flxzt/rnote/issues/1461
            let window_group = WindowGroup::new();
            window_group.add_window(&appwindow);
            appwindow.present();

            appwindow.overlays().tabview()
        }
    }
}

glib::wrapper! {
    pub(crate) struct RnApp(ObjectSubclass<imp::RnApp>)
        @extends gio::Application, gtk4::Application, adw::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl Default for RnApp {
    fn default() -> Self {
        Self::new()
    }
}

impl RnApp {
    pub(crate) fn new() -> Self {
        let mut flags = gio::ApplicationFlags::HANDLES_OPEN;
        if cfg!(windows) {
            // A portable copy must not forward its file to another installation.
            flags |= gio::ApplicationFlags::NON_UNIQUE;
        }
        glib::Object::builder()
            .property("application-id", config::APP_ID)
            .property("resource-base-path", config::APP_IDPATH)
            .property("flags", flags)
            .property("register-session", true)
            .build()
    }

    /// Returns the app settings, if the schema is found in the compiled gschema. If not, returns None.
    ///
    /// Callers that query the settings should implement good default fallback accordingly
    pub(crate) fn app_settings(&self) -> Option<gio::Settings> {
        self.imp().app_settings.clone()
    }

    pub(crate) fn settings_schema_found(&self) -> bool {
        self.app_settings().is_some()
    }

    pub(crate) fn new_appwindow_init_show(&self) {
        self.imp().new_appwindow_init_show(None, false);
    }

    pub(crate) fn new_appwindow_init_return_tab(&self) -> adw::TabView {
        self.imp().new_appwindow_init_return_tab()
    }
}
