//! GTK owns the Windows window. Its WebView2 child renders the signed-off board in CSS pixels.
use anyhow::{Context, Result, bail, ensure};
use classroom_link::{Classroom, Inbox, SavedFile};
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
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongW, STYLESTRUCT, SetWindowLongW, WM_NCDESTROY, WM_STYLECHANGING,
            WS_MAXIMIZEBOX,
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
    link: Option<Arc<Classroom>>,
    offline: Option<Inbox>,
    doc: PathBuf,
    images: Mutex<HashMap<String, Vec<u8>>>,
    file_lock: Mutex<()>,
}
impl Host {
    fn files(&self) -> Result<Vec<SavedFile>> {
        if let Some(link) = &self.link {
            link.inbox.saved()
        } else {
            self.offline
                .as_ref()
                .context("资料库被其他白板占用")?
                .saved()
        }
    }
    fn file(&self, id: &str) -> Result<SavedFile> {
        self.files()?
            .into_iter()
            .find(|f| f.id == id)
            .context("资料未保存或已移除")
    }
    fn image(&self, id: &str) -> Result<(String, Vec<u8>)> {
        if let Some(bytes) = self.images.lock().unwrap().get(id) {
            return Ok(("image/png".into(), bytes.clone()));
        }
        let f = self.file(id)?;
        ensure!(
            matches!(f.content_type.as_str(), "image/png" | "image/jpeg"),
            "资料类型不是图片"
        );
        Ok((f.content_type, std::fs::read(f.path)?))
    }
    fn resource(&self, path: &str) -> (u16, String, Cow<'static, [u8]>) {
        match path {
            "/" | "/index.html" => (200, "text/html; charset=utf-8".into(), Cow::Borrowed(INDEX)),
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
    /// Prefer the interface used by the default route over virtual adapters. UDP connect selects a route without sending a packet.
    fn addresses(port: u16) -> Vec<String> {
        let preferred = std::net::UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| {
            s.connect("192.0.2.1:9").ok()?;
            Some(s.local_addr().ok()?.ip())
        });
        let mut ips: Vec<_> = if_addrs::get_if_addrs()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|a| match a.ip() {
                std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => Some(ip),
                _ => None,
            })
            .collect();
        ips.sort_by_key(|ip| {
            (
                Some(std::net::IpAddr::V4(*ip)) != preferred,
                ip.is_link_local(),
                *ip,
            )
        });
        ips.dedup();
        ips.into_iter().map(|ip| format!("{ip}:{port}")).collect()
    }

    fn call(&self, action: &str, args: &Value) -> Result<Value> {
        let link = || self.link.as_ref().context("局域网接收服务未启动");
        let asset = || args["id"].as_str().context("缺少资料编号");
        match action {
            "state"=>{
                let (peers,pending)=self.link.as_ref().map(|s|{
                    let p=s.pairings.lock().unwrap(); (p.online(),p.pending())
                }).unwrap_or_default();
                Ok(json!({"online":self.link.is_some(),"revision":self.link.as_ref().map_or(0,|s|s.received.load(Ordering::Relaxed)),"peers":peers,"pending":pending}))
            }
            "files"=>Ok(Value::Array(self.files()?.into_iter().map(|f|{
                let (ty,kind)=match f.content_type.as_str() {"image/png"|"image/jpeg"=>("image","image"),"text/html"=>("doc","html"),_=>("doc","pdf")};
                json!({"id":f.id,"name":f.display_name,"sender":f.sender_name,"senderId":f.sender_id,"savedAt":f.saved_at,"type":ty,"kind":kind})
            }).collect())),
            "connection"=>{
                let l=link()?;
                Ok(json!({"name":l.name,"fingerprint":l.fingerprint,"addresses":Self::addresses(l.port)}))
            }
            "invitation"=>{
                let l=link()?;
                let addresses=Self::addresses(l.port);
                let address=addresses.first().context("请将白板连接到教室局域网")?;
                let invite=l.pairings.lock().unwrap().invite();
                let fragment=url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("whiteboard","1").append_pair("address",address)
                    .append_pair("fingerprint",&l.fingerprint).append_pair("invite",&invite).append_pair("name",&l.name).finish();
                let (size,path)=classroom_link::qr_path(&format!("https://olateacher.amdox.com.cn/mobile/assistant/#{fragment}"))?;
                Ok(json!({"size":size,"path":path,"id":invite}))
            }
            "code"=>Ok(json!(link()?.pairings.lock().unwrap().issue_code())),
            "decide"=>{
                let allow=args["allow"].as_bool().context("缺少配对决定")?;
                ensure!(link()?.pairings.lock().unwrap().decide_request(asset()?,allow),"请求已过期，请让对方重新连接");
                Ok(Value::Null)
            }
            "teachingPage"=>{
                let f=self.file(asset()?)?;
                ensure!(f.content_type=="text/html","请选择教学网页");
                Ok(json!(std::fs::read_to_string(f.path)?))
            }
            "openFile"=>{
                let f=self.file(asset()?)?;
                ensure!(f.content_type=="application/pdf","请选择 PDF");
                open::that(f.path)?;Ok(Value::Null)
            }
            "fitInk"=>{
                let strokes:Vec<Vec<[f64;2]>>=serde_json::from_value(args["strokes"].clone())?;
                let figures=geometry_fit::recognize_ink(&strokes);
                Ok(fit_result(figures,strokes.first().and_then(|s|s.first()).copied()))
            }
            "fitImage"=>{
                #[derive(Deserialize)]struct Bounds{x:f64,y:f64,w:f64,h:f64}
                let b:Bounds=serde_json::from_value(args["bounds"].clone())?;
                let r:Bounds=serde_json::from_value(args["region"].clone())?;
                let (_,bytes)=self.image(asset()?)?;
                let bitmap=BitmapImage::from_image_bytes(&bytes,Vector2::new(b.x,b.y),ImageSizeOption::ImposeSize(Vector2::new(b.w,b.h)))?;
                let area=Aabb::new(Vector2::new(r.x,r.y),Vector2::new(r.x+r.w,r.y+r.h));
                Ok(fit_result(bitmap_outline(&bitmap,area),None))
            }
            "save"=>{
                let _file=self.file_lock.lock().unwrap();
                let lessons:Vec<Option<String>>=serde_json::from_value(args["lessons"].clone())?;
                classroom_document::save(&self.doc,&args["scene"],&lessons,&|id|self.image(id).map(|(_,b)|b))?;
                Ok(Value::Null)
            }
            "open"=>{
                let _file=self.file_lock.lock().unwrap();
                if !self.doc.is_file(){return Ok(Value::Null);}
                let (scene,images)=classroom_document::open(&self.doc)?;
                self.images.lock().unwrap().extend(images);Ok(scene)
            }
            _=>bail!("未知白板操作"),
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

fn attach(window: &ApplicationWindow, root: PathBuf, doc: Option<PathBuf>) -> Result<()> {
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
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "欧拉白板".into());
    let link = Classroom::start(&root, ([0, 0, 0, 0], 42831).into(), name)
        .map_err(|err| tracing::warn!("classroom receiver: {err}"))
        .ok();
    let offline = if link.is_none() {
        Inbox::open(&root.join("received"), "offline").ok()
    } else {
        None
    };
    let host = Arc::new(Host {
        link,
        offline,
        doc: doc.unwrap_or_else(|| root.join("随堂板书.rnote")),
        images: Mutex::default(),
        file_lock: Mutex::new(()),
    });
    let rpc = host.clone();
    let view: Rc<RefCell<Option<WebView>>> = Rc::default();
    let weak_view = Rc::downgrade(&view);
    let weak_window = window.downgrade();
    let mut context = WebContext::new(Some(root.join("webview")));
    let web = WebViewBuilder::new_with_web_context(&mut context)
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
    let app = Application::builder()
        .application_id("cn.olateacher.Whiteboard")
        .build();
    if doc.is_some() {
        app.set_flags(gtk4::gio::ApplicationFlags::NON_UNIQUE);
    }
    app.connect_activate(move |app| {
        if let Some(w) = app.active_window() {
            w.present();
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
        w.present();
        let root = glib::user_data_dir().join("OlaTeacherDisplay");
        if let Err(e) = attach(&w, root, doc.clone()) {
            let message = gtk4::Label::new(Some(&format!(
                "打开欧拉白板失败，请检查 Microsoft Edge WebView2 运行时。\n{e}"
            )));
            message.set_wrap(true);
            w.set_child(Some(&message));
            tracing::error!("classroom window: {e}");
        }
    });
    app.run_with_args::<&str>(&["欧拉白板"])
}
