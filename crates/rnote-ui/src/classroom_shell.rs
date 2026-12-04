//! GTK owns the Windows window. Its WebView2 child renders the signed-off board in CSS pixels.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use classroom_link::CloudDrive;
use gtk4::{Application, ApplicationWindow, glib, prelude::*};
use p2d::{bounding_volume::Aabb, math::Vector2};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use rnote_engine::classroom_document;
use rnote_engine::{
    pens::selector::{
        bitmap_outline,
        geometry_fit::{self, Figure, Fit},
    },
    strokes::{BitmapImage, resize::ImageSizeOption},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::HashMap,
    num::NonZeroIsize,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongW, GetWindowRect, SPI_GETWORKAREA, STYLESTRUCT, SWP_NOACTIVATE,
            SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, SystemParametersInfoW,
            WM_NCDESTROY, WM_STYLECHANGING, WS_MAXIMIZEBOX,
        },
    },
};
use wry::{
    Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

const ORIGIN: &str = "http://classroom.localhost";
const INDEX: &[u8] = include_bytes!("../data/classroom/index.html");
const BOARD_JS: &str = include_str!("../data/classroom/board.js");

struct Host {
    cloud: CloudDrive,
    doc: PathBuf,
    images: Mutex<HashMap<String, Vec<u8>>>,
    file_lock: Mutex<()>,
    // Documents explicitly opened in an external viewer belong only to this classroom login.
    downloads: Mutex<Option<(String, tempfile::TempDir)>>,
}
impl Host {
    fn image(&self, id: &str) -> Result<(String, Vec<u8>)> {
        let bytes = self
            .images
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .context("板书图片不存在")?;
        Ok(("image/png".into(), bytes))
    }

    fn cloud_file(&self, args: &Value, insert: bool) -> Result<Value> {
        let binding = args["binding"].as_str().context("请先登录")?;
        let file = self
            .cloud
            .read(args["id"].as_str().context("请选择文件")?, binding)?;
        let ext = std::path::Path::new(&file.name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if file.mime.starts_with("image/")
            || matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
            )
        {
            let reader =
                image::ImageReader::new(std::io::Cursor::new(&file.bytes)).with_guessed_format()?;
            let (w, h) = reader.into_dimensions()?;
            ensure!(u64::from(w) * u64::from(h) <= 32_000_000, "图片尺寸过大");
            let mut png = std::io::Cursor::new(Vec::new());
            image::load_from_memory(&file.bytes)?.write_to(&mut png, image::ImageFormat::Png)?;
            let current = self.cloud.call("cloudStatus", &Value::Null)?;
            ensure!(current["binding"] == binding, "课堂账号已退出");
            if insert {
                let asset = uuid::Uuid::new_v4().to_string();
                self.images
                    .lock()
                    .unwrap()
                    .insert(asset.clone(), png.into_inner());
                return Ok(json!({"asset":asset}));
            }
            return Ok(
                json!({"kind":"image","src":format!("data:image/png;base64,{}",STANDARD.encode(png.into_inner()))}),
            );
        }
        ensure!(!insert, "请选择图片");
        if file.mime.starts_with("text/")
            || matches!(ext.as_str(), "txt" | "md" | "htm" | "html" | "csv")
        {
            let html = file.mime.starts_with("text/html") || matches!(ext.as_str(), "htm" | "html");
            return Ok(
                json!({"kind":if html {"html"}else{"text"},"text":String::from_utf8_lossy(&file.bytes)}),
            );
        }
        let extension = match ext.as_str() {
            "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "odt" | "odp" | "ods"
            | "mp3" | "mp4" | "wav" | "webm" => ext.as_str(),
            _ if file.mime == "application/pdf" => "pdf",
            _ => bail!("此格式可用「另存为」下载原件"),
        };
        let mut active = self.downloads.lock().unwrap();
        ensure!(
            self.cloud.call("cloudStatus", &Value::Null)?["binding"] == binding,
            "课堂账号已退出"
        );
        if active.as_ref().is_none_or(|(id, _)| id != binding) {
            *active = Some((
                binding.to_owned(),
                tempfile::Builder::new()
                    .prefix("OlaWhiteboard-")
                    .tempdir()?,
            ));
        }
        let path = active.as_ref().unwrap().1.path().join(format!(
            "{}.{}",
            uuid::Uuid::new_v4(),
            extension
        ));
        std::fs::write(&path, file.bytes)?;
        open::that(&path).context("无法打开文件，请检查是否安装了对应的查看器")?;
        Ok(json!({"kind":"external"}))
    }

    fn resource(&self, path: &str) -> (u16, String, Cow<'static, [u8]>) {
        match path {
            "/" | "/index.html" => (200, "text/html; charset=utf-8".into(), Cow::Borrowed(INDEX)),
            "/cloud-ui.js" => (
                200,
                "text/javascript; charset=utf-8".into(),
                Cow::Borrowed(include_bytes!("../data/classroom/cloud-ui.js")),
            ),
            "/board-tools.js" => (
                200,
                "text/javascript; charset=utf-8".into(),
                Cow::Borrowed(include_bytes!("../data/classroom/board-tools.js")),
            ),
            "/board-tool-input.js" => (
                200,
                "text/javascript; charset=utf-8".into(),
                Cow::Borrowed(include_bytes!("../data/classroom/board-tool-input.js")),
            ),
            "/board.js" => (
                200,
                "text/javascript; charset=utf-8".into(),
                Cow::Owned(
                    format!(
                        "const frameTemplates = {};\nconst schoolFigures = {};\n{BOARD_JS}",
                        classroom_document::FRAME_TEMPLATES,
                        school_catalog()
                    )
                    .into_bytes(),
                ),
            ),
            "/ola.svg" => (
                200,
                "image/svg+xml".into(),
                Cow::Borrowed(include_bytes!("../data/classroom/ola.svg")),
            ),
            _ => match path
                .strip_prefix("/assets/")
                .and_then(|id| self.image(id).ok())
            {
                Some((mime, data)) => (200, mime, Cow::Owned(data)),
                None => (404, "text/plain".into(), Cow::Borrowed(b"")),
            },
        }
    }
    fn call(&self, action: &str, args: &Value) -> Result<Value> {
        let asset = || args["id"].as_str().context("缺少资料编号");
        match action {
            "renderToolItem" => classroom_document::render_tool_item(&args["item"]),
            "invertColors" => {
                let colors: Vec<String> = serde_json::from_value(args["colors"].clone())?;
                let mut result = serde_json::Map::new();
                for hex in colors {
                    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16)?;
                    let channel = |shift: u32| f64::from((rgb >> shift) & 255) / 255.;
                    let c = rnote_compose::Color::new(channel(16), channel(8), channel(0), 1.)
                        .to_inverted_brightness_color();
                    let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
                    result.insert(
                        hex,
                        json!(format!(
                            "#{:02x}{:02x}{:02x}",
                            byte(c.r),
                            byte(c.g),
                            byte(c.b)
                        )),
                    );
                }
                Ok(Value::Object(result))
            }
            "boardFonts" => {
                let fonts: std::collections::BTreeSet<_> = rnote_engine::svg::USVG_FONTDB
                    .faces()
                    .filter_map(|face| face.families.first().map(|(name, _)| name.as_str()))
                    .collect();
                Ok(json!(fonts))
            }
            "cloudRead" => self.cloud_file(args, false),
            "cloudInsert" => self.cloud_file(args, true),
            "cloudSaveBoard" => {
                let binding = args["binding"].as_str().context("请先在课堂连接登录")?;
                ensure!(
                    self.cloud.call("cloudStatus", &Value::Null)?["binding"] == binding,
                    "请先在课堂连接登录"
                );
                let name = args["name"].as_str().context("请输入文件名")?;
                let lessons: Vec<Option<String>> = serde_json::from_value(args["lessons"].clone())?;
                let bytes = classroom_document::encode(&args["scene"], &lessons, &|id| {
                    self.image(id).map(|(_, bytes)| bytes)
                })?;
                self.cloud
                    .save_board(binding, name, args["parentId"].as_str(), &bytes)
            }
            "cloudOpenLogin" => {
                let url = self.cloud.call("cloudLoginUrl", args)?;
                open::that(url.as_str().context("授权页已失效")?)?;
                Ok(Value::Null)
            }
            "cloudLogout" => {
                let result = self.cloud.call(action, args);
                let mut downloads = self.downloads.lock().unwrap();
                if downloads
                    .as_ref()
                    .is_some_and(|(id, _)| Some(id.as_str()) == args["binding"].as_str())
                {
                    downloads.take();
                }
                result
            }
            name if name.starts_with("cloud") => self.cloud.call(name, args),
            "fitInk" => {
                let strokes: Vec<Vec<[f64; 2]>> = serde_json::from_value(args["strokes"].clone())?;
                let figures = geometry_fit::recognize_ink(&strokes);
                Ok(fit_result(
                    figures,
                    strokes.first().and_then(|s| s.first()).copied(),
                ))
            }
            "fitImage" => {
                #[derive(Deserialize)]
                struct Bounds {
                    x: f64,
                    y: f64,
                    w: f64,
                    h: f64,
                }
                let b: Bounds = serde_json::from_value(args["bounds"].clone())?;
                let r: Bounds = serde_json::from_value(args["region"].clone())?;
                let (_, bytes) = self.image(asset()?)?;
                let bitmap = BitmapImage::from_image_bytes(
                    &bytes,
                    Vector2::new(b.x, b.y),
                    ImageSizeOption::ImposeSize(Vector2::new(b.w, b.h)),
                )?;
                let area = Aabb::new(Vector2::new(r.x, r.y), Vector2::new(r.x + r.w, r.y + r.h));
                Ok(fit_result(bitmap_outline(&bitmap, area), None))
            }
            "save" => {
                let _file = self.file_lock.lock().unwrap();
                let lessons: Vec<Option<String>> = serde_json::from_value(args["lessons"].clone())?;
                classroom_document::save(&self.doc, &args["scene"], &lessons, &|id| {
                    self.image(id).map(|(_, b)| b)
                })?;
                Ok(Value::Null)
            }
            "open" => {
                let _file = self.file_lock.lock().unwrap();
                if !self.doc.is_file() {
                    return Ok(Value::Null);
                }
                let (scene, images) = classroom_document::open(&self.doc)?;
                self.images.lock().unwrap().extend(images);
                Ok(scene)
            }
            _ => bail!("未知白板操作"),
        }
    }
}

fn school_catalog() -> &'static str {
    static JSON: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let entries:Vec<_>=geometry_fit::school::CATALOG.iter().map(|t|json!({
            "key":t.key,"name":t.name,"terms":t.terms,"group":if t.solid {"solid"}else{"plane"},
            "polygon":t.form==geometry_fit::school::Form::Polygon,"aspect":t.aspect,"variants":t.variants
        })).collect();
        serde_json::to_string(&entries).expect("classroom geometry catalog")
    });
    &JSON
}

fn fit_result(fit: Fit, start: Option<[f64; 2]>) -> Value {
    let pt = |p: [f64; 2]| json!({"x":p[0],"y":p[1]});
    // Consistent vertex order keeps the first pen corner and the lesson's annotation handles.
    let order_triangle = |v: &mut [[f64; 2]]| {
        if let Some(start) = start {
            let dist = |p: [f64; 2]| (p[0] - start[0]).hypot(p[1] - start[1]);
            let first = (0..3)
                .min_by(|&a, &b| dist(v[a]).total_cmp(&dist(v[b])))
                .unwrap();
            v.rotate_left(first);
            if v[1][0] > v[2][0] {
                v.swap(1, 2);
            }
        }
    };
    let encode = |figure: Figure| match figure {
        Figure::School {
            kind,
            mut pts,
            variant,
        } => {
            if kind.ends_with("triangle") {
                order_triangle(&mut pts);
            }
            json!({"kind":kind,"pts":pts.into_iter().map(pt).collect::<Vec<_>>(),"variant":variant})
        }
        Figure::Line(mut ends) => {
            if let Some(p) = start {
                let dist = |q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
                if dist(ends[1]) < dist(ends[0]) {
                    ends.swap(0, 1);
                }
            }
            json!({"kind":"line","pts":ends.map(pt)})
        }
        Figure::Rectangle(v) => json!({"kind":"rect","pts":v.map(pt)}),
        Figure::Triangle(mut v) => {
            order_triangle(&mut v);
            json!({"kind":"triangle","pts":v.map(pt)})
        }
        Figure::Oval {
            center,
            radii,
            angle,
        } => {
            let kind = if radii[0] == radii[1] {
                "circle"
            } else {
                "ellipse"
            };
            json!({"kind":kind,"pts":[pt(center),pt([center[0]+radii[0],center[1]+radii[1]])],"angle":angle})
        }
    };
    match fit {
        Fit::None => Value::Null,
        Fit::Certain(figure) => encode(figure),
        Fit::Candidates(choices) => {
            json!({"candidates":choices.into_iter().map(encode).collect::<Vec<_>>()})
        }
    }
}

struct Parent(gdk4_win32::Win32Surface);
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle =
            NonZeroIsize::new(self.0.handle().0 as isize).ok_or(HandleError::Unavailable)?;
        // The GTK surface is kept alive for the lifetime of this borrow on the GUI thread.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(handle)))
        })
    }
}

// GTK's undecorated window omits WS_MAXIMIZEBOX and reapplies its styles on restore.
// Keep the system maximize command available to the native WebView2 caption hit regions.
unsafe extern "system" fn keep_caption_style(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if message == WM_STYLECHANGING && wparam as i32 == GWL_STYLE {
            // For this message Windows supplies a writable STYLESTRUCT for this HWND.
            (*(lparam as *mut STYLESTRUCT)).styleNew |= WS_MAXIMIZEBOX;
        } else if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(keep_caption_style), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

#[derive(Deserialize)]
struct Command {
    id: u64,
    action: String,
    args: Value,
}

// The splash has a logical size, while its artwork has two pixels per unit for classroom screens.
fn startup_card() -> gtk4::DrawingArea {
    let artwork = cairo::ImageSurface::create_from_png(
        &mut &include_bytes!("../data/classroom/startup.png")[..],
    )
    .expect("valid classroom startup artwork");
    let card = gtk4::DrawingArea::new();
    card.update_property(&[gtk4::accessible::Property::Label("正在打开欧拉白板")]);
    card.set_draw_func(move |_, ctx, width, height| {
        ctx.scale(
            f64::from(width) / f64::from(artwork.width()),
            f64::from(height) / f64::from(artwork.height()),
        );
        if ctx.set_source_surface(&artwork, 0., 0.).is_ok() {
            let _ = ctx.paint();
        }
    });
    card
}

// Center the installed application's startup card in the work area.
fn center_startup(window: &ApplicationWindow) {
    let Some(surface) = window.surface().and_downcast::<gdk4_win32::Win32Surface>() else {
        return;
    };
    let mut work = RECT::default();
    let mut card = RECT::default();
    unsafe {
        let hwnd = surface.handle().0 as HWND;
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) != 0
            && GetWindowRect(hwnd, &mut card) != 0
        {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                (work.left + work.right - (card.right - card.left)) / 2,
                (work.top + work.bottom - (card.bottom - card.top)) / 2,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
    }
}

fn show_startup_card(app: &Application, board: &ApplicationWindow) -> ApplicationWindow {
    let startup = ApplicationWindow::builder()
        .application(app)
        .title("欧拉白板")
        .decorated(false)
        .resizable(false)
        .default_width(540)
        .default_height(270)
        .build();
    startup.set_child(Some(&startup_card()));
    let board = board.downgrade();
    startup.connect_close_request(move |_| {
        if let Some(board) = board.upgrade()
            && !board.is_visible()
        {
            board.close();
        }
        glib::Propagation::Proceed
    });
    startup.present();
    center_startup(&startup);
    startup
}

fn attach(
    window: &ApplicationWindow,
    startup: Option<&ApplicationWindow>,
    root: PathBuf,
    doc: Option<PathBuf>,
) -> Result<()> {
    let parent = Parent(
        window
            .surface()
            .context("无法取得窗口")?
            .downcast()
            .map_err(|_| anyhow::anyhow!("缺少 Windows 窗口"))?,
    );
    // Both calls execute on the GTK thread while the realized parent surface owns its HWND.
    unsafe {
        let hwnd = parent.0.handle().0 as HWND;
        ensure!(
            SetWindowSubclass(hwnd, Some(keep_caption_style), 1, 0) != 0,
            "无法启用窗口标题栏"
        );
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        SetWindowLongW(hwnd, GWL_STYLE, style | WS_MAXIMIZEBOX as i32);
    }
    let icon = gtk4::gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!(
        "../data/classroom/ola.png"
    )))?;
    if let Ok(toplevel) = parent
        .0
        .clone()
        .upcast::<gtk4::gdk::Surface>()
        .downcast::<gtk4::gdk::Toplevel>()
    {
        toplevel.set_icon_list(&[icon]);
    }
    // Classroom login and the drive have no dependency on LAN discovery or a listening socket.
    #[cfg(debug_assertions)]
    let cloud = match std::env::var("OLA_WHITEBOARD_TEST_ORIGIN") {
        Ok(value) if value.starts_with("http://127.0.0.1:") => CloudDrive::new(&value)?,
        _ => CloudDrive::production(),
    };
    #[cfg(not(debug_assertions))]
    let cloud = CloudDrive::production();
    let host = Arc::new(Host {
        cloud,
        downloads: Mutex::default(),
        doc: doc.unwrap_or_else(|| root.join("随堂板书.rnote")),
        images: Mutex::default(),
        file_lock: Mutex::new(()),
    });
    let rpc = host.clone();
    let view: Rc<RefCell<Option<WebView>>> = Rc::default();
    let weak_view = Rc::downgrade(&view);
    let weak_window = window.downgrade();
    let on_loaded = {
        let window = weak_window.clone();
        let startup = startup.map(ApplicationWindow::downgrade);
        move |event: wry::PageLoadEvent, url: String| {
            let card = startup.as_ref().and_then(|window| window.upgrade());
            if matches!(event, wry::PageLoadEvent::Finished)
                && url == format!("{ORIGIN}/index.html")
                && let Some(window) = window.upgrade()
                && !window.is_visible()
                && (startup.is_none() || card.as_ref().is_some_and(WidgetExt::is_visible))
            {
                window.present();
                if let Some(card) = card {
                    card.close();
                }
            }
        }
    };
    let mut context = WebContext::new(Some(root.join("webview")));
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_on_page_load_handler(on_loaded)
        .with_custom_protocol("classroom".into(), move |_, req| {
            let (status, ty, bytes) = host.resource(req.uri().path());
            wry::http::Response::builder()
                .status(status)
                .header("Content-Type", ty)
                .header("X-Content-Type-Options", "nosniff")
                .body(bytes)
                .unwrap()
        })
        .with_navigation_handler(|url| {
            matches!(
                url.as_str(),
                "http://classroom.localhost/"
                    | "http://classroom.localhost/index.html"
                    | "classroom://localhost/index.html"
                    | "about:blank"
                    | "about:srcdoc"
            )
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            if req.uri().authority().map(|s| s.as_str()) != Some("classroom.localhost") {
                return;
            }
            let Ok(cmd) = serde_json::from_str::<Command>(req.body()) else {
                return;
            };
            let rpc = rpc.clone();
            let weak_view = weak_view.clone();
            let window = weak_window.clone();
            glib::spawn_future_local(async move {
                let result = match cmd.action.as_str() {
                    "cloudSaveAs" => {
                        async {
                            let w = window.upgrade().context("白板已关闭")?;
                            let dialog = gtk4::FileDialog::new();
                            let name = cmd.args["name"].as_str().unwrap_or("课堂资料");
                            let safe =
                                name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
                            dialog.set_initial_name(Some(&safe));
                            let destination = match dialog.save_future(Some(&w)).await {
                                Ok(file) => file.path().context("请选择本机文件夹")?,
                                Err(e) if e.matches(gtk4::DialogError::Dismissed) => {
                                    return Ok(Value::Null);
                                }
                                Err(e) => return Err(e.into()),
                            };
                            blocking::unblock(move || -> Result<Value> {
                                use std::io::Write;
                                let binding = cmd.args["binding"].as_str().context("请先登录")?;
                                let file = rpc.cloud.read(
                                    cmd.args["id"].as_str().context("请选择资料")?,
                                    binding,
                                )?;
                                let mut temp = tempfile::NamedTempFile::new_in(
                                    destination.parent().context("请选择文件夹")?,
                                )?;
                                temp.write_all(&file.bytes)?;
                                temp.flush()?;
                                ensure!(
                                    rpc.cloud.call("cloudStatus", &Value::Null)?["binding"]
                                        == binding,
                                    "课堂账号已退出"
                                );
                                temp.persist(destination)?;
                                Ok(json!(true))
                            })
                            .await
                        }
                        .await
                    }
                    "windowState" | "toggleMaximize" | "fullscreen" => {
                        window.upgrade().context("白板已关闭").map(|w| {
                            match cmd.action.as_str() {
                                "toggleMaximize" if w.is_fullscreen() => {
                                    w.unfullscreen();
                                    w.unmaximize();
                                }
                                "toggleMaximize" if w.is_maximized() => w.unmaximize(),
                                "toggleMaximize" => w.maximize(),
                                "fullscreen" if w.is_fullscreen() => w.unfullscreen(),
                                "fullscreen" => w.fullscreen(),
                                _ => {}
                            }
                            json!(w.is_maximized() || w.is_fullscreen())
                        })
                    }
                    _ => blocking::unblock(move || rpc.call(&cmd.action, &cmd.args)).await,
                };
                let (ok, value) = match result {
                    Ok(v) => (true, v),
                    Err(e) => (false, json!(e.to_string())),
                };
                if let Some(view) = weak_view.upgrade()
                    && let Some(web) = view.borrow().as_ref()
                {
                    let _ = web.evaluate_script(&format!(
                        "window.classroomReply?.({},{ok},{value})",
                        cmd.id
                    ));
                }
            });
        })
        .with_hotkeys_zoom(false)
        .with_url(format!("{ORIGIN}/index.html"))
        .build_as_child(&parent)?;
    *view.borrow_mut() = Some(web);
    // Snap, caption double-clicks and system shortcuts can change the native state independently of the button.
    let notify_window_state = {
        let view = Rc::downgrade(&view);
        move |w: &ApplicationWindow| {
            if let Some(view) = view.upgrade()
                && let Some(web) = view.borrow().as_ref()
            {
                let expanded = w.is_maximized() || w.is_fullscreen();
                let _ = web.evaluate_script(&format!("window.classroomWindowState?.({expanded})"));
            }
        }
    };
    window.connect_maximized_notify(notify_window_state.clone());
    window.connect_fullscreened_notify(notify_window_state);
    let weak = window.downgrade();
    let last = Cell::new((0, 0, 0));
    glib::timeout_add_local(Duration::from_millis(80), move || {
        let Some(w) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let size = (w.width(), w.height(), w.scale_factor());
        if size.0 > 0
            && size.1 > 0
            && last.replace(size) != size
            && let Some(web) = view.borrow().as_ref()
        {
            let _ = web.set_bounds(Rect {
                position: LogicalPosition::new(0, 0).into(),
                size: LogicalSize::new(size.0, size.1).into(),
            });
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}

pub fn run(doc: Option<PathBuf>) -> glib::ExitCode {
    let mut application_id = String::from("cn.olateacher.Whiteboard");
    // Only copies sharing the same board directory should activate one another's window.
    if std::env::var_os("XDG_DATA_HOME").is_some() {
        let data_home = glib::user_data_dir();
        let path = data_home.canonicalize().unwrap_or(data_home);
        let digest = glib::compute_checksum_for_data(
            glib::ChecksumType::Sha256,
            path.as_os_str().as_encoded_bytes(),
        )
        .expect("GLib supports SHA-256");
        application_id.push_str(&format!(".p{digest}"));
    }
    let app = Application::builder()
        .application_id(application_id)
        .build();
    if doc.is_some() {
        app.set_flags(gtk4::gio::ApplicationFlags::NON_UNIQUE);
    }
    // The portable launcher keeps its own card visible until this process has a window.
    let launcher_has_card =
        std::env::var_os("OLA_WHITEBOARD_PORTABLE_CARD").is_some_and(|value| value == "1");
    app.connect_activate(move |app| {
        let windows = app.windows();
        if !windows.is_empty() {
            // A second activation can arrive while the first board is still hidden during startup.
            if let Some(window) = windows.iter().find(|window| window.is_visible()) {
                window.present();
            }
            return;
        }
        let w = ApplicationWindow::builder()
            .application(app)
            .title("欧拉白板")
            .decorated(false)
            .default_width(1280)
            .default_height(720)
            .build();
        w.maximize();
        gtk4::prelude::WidgetExt::realize(&w);
        let startup = (!launcher_has_card).then(|| show_startup_card(app, &w));
        let doc = doc.clone();
        let root = glib::user_data_dir().join("OlaTeacherDisplay");
        // Let GTK paint the startup card before starting the synchronous WebView2 initialization.
        glib::idle_add_local_once(move || {
            if startup.as_ref().is_some_and(|card| !card.is_visible()) {
                return;
            }
            if let Err(e) = attach(&w, startup.as_ref(), root, doc) {
                let message = gtk4::Label::new(Some(&format!(
                    "打开欧拉白板失败，请检查 Microsoft Edge WebView2 运行时。\n{e}"
                )));
                message.set_wrap(true);
                w.set_child(Some(&message));
                w.present();
                if let Some(card) = startup {
                    card.close();
                }
                tracing::error!("classroom window: {e}");
            }
        });
    });
    app.run_with_args::<&str>(&["欧拉白板"])
}
