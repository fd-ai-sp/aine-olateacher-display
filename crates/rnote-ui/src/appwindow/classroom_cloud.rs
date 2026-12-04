use super::classroom::{chrome, drawer_heading, replace_board};
use super::classroom_chrome::icon;
use super::classroom_exit::BoardChange;
use super::classroom_tools::ResourcePanel;
use crate::filetype::{board_file_name, is_board_extension};
use crate::{RnAppWindow, utils::atomic_save_to_file_future};
use adw::prelude::*;
use anyhow::{Context, Result, bail, ensure};
use classroom_link::{CloudDrive, DriveFile};
use futures::{StreamExt, channel::mpsc};
use gtk4::{self as gtk, gdk, glib, pango};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    io::Cursor,
    path::Path,
    rc::Rc,
    sync::{Mutex, OnceLock},
};
use tempfile::TempDir;

static DRIVE: OnceLock<CloudDrive> = OnceLock::new();
static DOWNLOADS: Mutex<Option<(String, TempDir)>> = Mutex::new(None);

fn cloud() -> &'static CloudDrive {
    DRIVE.get_or_init(|| {
        #[cfg(debug_assertions)]
        if let Ok(address) = std::env::var("OLA_WHITEBOARD_TEST_ORIGIN")
            && address.starts_with("http://127.0.0.1:")
            && let Ok(drive) = CloudDrive::new(&address)
        {
            return drive;
        }
        CloudDrive::production()
    })
}

pub(super) async fn call(action: &'static str, args: Value) -> Result<Value> {
    blocking::unblock(move || cloud().call(action, &args)).await
}

pub(super) fn clear_downloads(binding: Option<&str>) {
    let mut downloads = DOWNLOADS.lock().unwrap();
    if binding.is_none_or(|id| downloads.as_ref().is_some_and(|(current, _)| current == id)) {
        *downloads = None;
    }
}

pub(super) fn panel<W: IsA<gtk::Window>>(
    parent: &W,
    title: &str,
    width: i32,
    height: i32,
) -> (gtk::Window, gtk::Box) {
    let dialog = gtk::Window::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(width)
        .default_height(height)
        .build();
    dialog.add_css_class("ola-panel");
    let body = gtk::Box::new(gtk::Orientation::Vertical, 9);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    body.set_margin_start(12);
    body.set_margin_end(12);
    dialog.set_child(Some(&body));
    dialog.present();
    (dialog, body)
}

pub(super) fn status_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_wrap(true);
    label.set_xalign(0.);
    label
}

fn verify_binding(binding: &str) -> Result<()> {
    let current = cloud().call("cloudStatus", &Value::Null)?;
    ensure!(
        current["binding"] == binding,
        "课堂账号已变动，请重新打开云盘"
    );
    Ok(())
}

pub(super) fn show_drive(window: &RnAppWindow) {
    show_cloud(window, false);
}

pub(super) fn show_board_save(window: &RnAppWindow) {
    show_cloud(window, true);
}

fn show_cloud(window: &RnAppWindow, save_requested: bool) {
    let window = window.downgrade();
    glib::spawn_future_local(async move {
        let result = call("cloudStatus", Value::Null).await;
        let Some(window) = window.upgrade() else {
            return;
        };
        match result {
            Ok(account) => {
                if let Some(binding) = account["binding"].as_str() {
                    let board_owner = account["name"].as_str().unwrap_or("当前老师");
                    let suggested_name = if save_requested {
                        match save_board(&window, binding, None, None, true).await {
                            Ok(BoardSave::PickFolder(name)) => Some(name),
                            Ok(BoardSave::Saved) => {
                                window.overlays().dispatch_toast_text(
                                    "板书已另存到云盘",
                                    crate::overlays::TEXT_TOAST_TIMEOUT_DEFAULT,
                                );
                                return;
                            }
                            Ok(BoardSave::Cancelled) => return,
                            Err(error) => {
                                window.overlays().dispatch_toast_error(&error.to_string());
                                return;
                            }
                        }
                    } else {
                        None
                    };
                    drive_panel(&window, binding.to_owned(), board_owner, suggested_name).await;
                } else {
                    super::classroom_login::show_connection(&window);
                }
            }
            Err(error) => {
                window.overlays().dispatch_toast_error(&error.to_string());
            }
        }
    });
}

#[derive(Clone)]
struct Node {
    id: String,
    name: String,
    mime: String,
    date: String,
}

impl Node {
    fn from_row(row: &Value) -> Option<Self> {
        Some(Self {
            id: row["id"].as_str()?.into(),
            name: row["name"].as_str()?.into(),
            mime: row["mime"].as_str().unwrap_or_default().into(),
            date: row["updatedAt"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(10)
                .collect(),
        })
    }
}

#[derive(Clone)]
enum Action {
    Refresh,
    Folder(Node),
    Parent,
    Open(Node),
    Insert(Node),
    Download(Node),
    Save(bool),
    Close,
}

fn action_button(label: &str, tx: &mpsc::UnboundedSender<Action>, action: Action) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("ola-drive-action");
    let tx = tx.clone();
    button.connect_clicked(move |_| {
        let _ = tx.unbounded_send(action.clone());
    });
    button
}

async fn drive_panel(
    window: &RnAppWindow,
    binding: String,
    owner: &str,
    suggested_name: Option<String>,
) {
    let Some(chrome) = chrome(window) else { return };
    chrome.set_connected(true);
    let dialog = window.upcast_ref::<gtk::Window>();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 5);
    body.add_css_class("ola-drive");
    body.add_css_class("ola-popup-card");
    body.append(&drawer_heading(window, "我的云盘", Some(owner)));
    let (tx, mut rx) = mpsc::unbounded();
    let closed = Rc::new(Cell::new(false));
    body.connect_parent_notify({
        let closed = closed.clone();
        let tx = tx.clone();
        move |body| {
            if body.parent().is_none() {
                closed.set(true);
                let _ = tx.unbounded_send(Action::Close);
            }
        }
    });

    let navigation = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    navigation.add_css_class("ola-drive-nav");
    let parent = action_button("上一级", &tx, Action::Parent);
    let refresh = action_button("刷新", &tx, Action::Refresh);
    let location = gtk::Label::builder()
        .label("根目录")
        .hexpand(true)
        .xalign(0.)
        .ellipsize(pango::EllipsizeMode::Start)
        .max_width_chars(22)
        .build();
    navigation.append(&parent);
    navigation.append(&location);
    navigation.append(&refresh);
    body.append(&navigation);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("ola-drive-list");
    body.append(&drive_filters(&list));
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .overlay_scrolling(false)
        .propagate_natural_height(true)
        .min_content_height(56)
        .max_content_height(124)
        .child(&list)
        .build();
    body.append(&scroll);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.add_css_class("ola-drive-footer");
    footer.set_homogeneous(true);
    footer.append(&action_button("另存到当前目录", &tx, Action::Save(false)));
    footer.append(&action_button("另存到默认目录", &tx, Action::Save(true)));
    let status = status_label("");
    status.add_css_class("ola-drive-status");
    status.set_wrap_mode(pango::WrapMode::WordChar);
    status.set_ellipsize(pango::EllipsizeMode::End);
    status.set_lines(2);
    status.set_max_width_chars(32);
    status.set_visible(false);
    status.connect_label_notify(|label| {
        let text = label.label();
        label.set_visible(!text.is_empty());
        label.set_tooltip_text(Some(&text));
    });
    body.append(&status);
    body.append(&footer);

    if !chrome.open_resource(ResourcePanel::Drive, &body) {
        return;
    }
    let mut folders: Vec<Node> = vec![];
    let _ = tx.unbounded_send(Action::Refresh);
    while let Some(action) = rx.next().await {
        if closed.get() || matches!(action, Action::Close) {
            break;
        }
        navigation.set_sensitive(false);
        list.set_sensitive(false);
        footer.set_sensitive(false);
        status.set_text("正在处理…");

        let outcome: Result<()> = async {
            match action {
                Action::Refresh | Action::Folder(_) | Action::Parent => {
                    let mut path = folders.clone();
                    let folder_changed = !matches!(action, Action::Refresh);
                    match action {
                        Action::Folder(folder) => path.push(folder),
                        Action::Parent => {
                            path.pop();
                        }
                        _ => (),
                    }
                    let folder = path.last().map_or("", |node| node.id.as_str());
                    let listing =
                        call("cloudList", json!({ "binding":binding, "parentId":folder })).await?;
                    if closed.get() {
                        return Ok(());
                    }
                    folders = path;
                    while let Some(row) = list.first_child() {
                        list.remove(&row);
                    }
                    let rows = listing.as_array().context("云盘目录响应无效")?;
                    for row in rows {
                        let Some(node) = Node::from_row(row) else {
                            continue;
                        };
                        list.append(&file_row(node, row["nodeType"] == "folder", &tx));
                    }
                    if folder_changed {
                        scroll.vadjustment().set_value(0.);
                    }
                    chrome.update_drive_badge(rows.len());
                    let display = if folders.is_empty() {
                        "根目录".to_owned()
                    } else {
                        folders
                            .iter()
                            .map(|node| node.name.as_str())
                            .collect::<Vec<_>>()
                            .join(" / ")
                    };
                    location.set_text(&display);
                    location.set_tooltip_text(Some(&display));
                    parent.set_sensitive(!folders.is_empty());
                    status.set_text(if rows.is_empty() {
                        "此目录暂无资料"
                    } else {
                        ""
                    });
                }
                Action::Open(ref node) | Action::Insert(ref node) | Action::Download(ref node) => {
                    let id = node.id.clone();
                    let account = binding.clone();
                    let file = blocking::unblock(move || {
                        let file = cloud().read(&id, &account)?;
                        if image_file(&file.mime, &extension(&file.name))
                            && extension(&file.name) != "svg"
                        {
                            let reader = image::ImageReader::new(Cursor::new(&file.bytes))
                                .with_guessed_format()?;
                            let (w, h) = reader.into_dimensions()?;
                            ensure!(u64::from(w) * u64::from(h) <= 32_000_000, "图片尺寸过大");
                        }
                        Ok::<_, anyhow::Error>(file)
                    })
                    .await?;
                    if closed.get() {
                        return Ok(());
                    }
                    match &action {
                        Action::Download(_) => {
                            download(dialog, &binding, file).await?;
                            status.set_text("");
                        }
                        Action::Insert(_) => {
                            let canvas = window.active_tab_canvas().context("请先打开板书")?;
                            let ext = extension(&file.name);
                            if ext == "svg" || file.mime == "image/svg+xml" {
                                canvas
                                    .load_in_vectorimage_bytes(
                                        file.bytes,
                                        None,
                                        window.respect_borders(),
                                    )
                                    .await?;
                            } else {
                                canvas
                                    .load_in_bitmapimage_bytes(
                                        file.bytes,
                                        None,
                                        window.respect_borders(),
                                    )
                                    .await?;
                            }
                            if !closed.get() {
                                chrome.close_resource(ResourcePanel::Drive);
                            }
                        }
                        _ => {
                            if open_file(window, dialog, &binding, file, &closed).await?
                                && !closed.get()
                            {
                                chrome.close_resource(ResourcePanel::Drive);
                            }
                            status.set_text("");
                        }
                    }
                }
                Action::Save(default_folder) => {
                    let parent = if default_folder {
                        None
                    } else {
                        Some(
                            folders
                                .last()
                                .map(|node| node.id.clone())
                                .unwrap_or_default(),
                        )
                    };
                    if matches!(
                        save_board(window, &binding, parent, suggested_name.as_deref(), false)
                            .await?,
                        BoardSave::Saved
                    ) {
                        window
                            .overlays()
                            .dispatch_toast_text("板书已另存到云盘", None);
                        let _ = tx.unbounded_send(Action::Refresh);
                    }
                    status.set_text("");
                }
                Action::Close => {}
            }
            Ok(())
        }
        .await;
        if closed.get() {
            break;
        }
        if let Err(error) = outcome {
            status.set_text(&error.to_string());
        }
        navigation.set_sensitive(true);
        list.set_sensitive(true);
        footer.set_sensitive(true);
    }
}

fn drive_filters(list: &gtk::ListBox) -> gtk::Box {
    let filters = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    filters.set_homogeneous(true);
    filters.add_css_class("ola-drive-filters");
    let selected = Rc::new(Cell::new("all"));
    list.set_filter_func({
        let selected = selected.clone();
        move |row| {
            selected.get() == "all"
                || row.child().is_some_and(|child| {
                    child.has_css_class(selected.get()) || child.has_css_class("folder")
                })
        }
    });
    let mut first: Option<gtk::ToggleButton> = None;
    for (label, key) in [("全部", "all"), ("图片", "image"), ("文档", "document")] {
        let button = gtk::ToggleButton::with_label(label);
        if let Some(first) = first.as_ref() {
            button.set_group(Some(first));
        } else {
            button.set_active(true);
            first = Some(button.clone());
        }
        button.connect_toggled(glib::clone!(
            #[weak]
            list,
            #[strong]
            selected,
            move |button| if button.is_active() {
                selected.set(key);
                list.invalidate_filter();
            }
        ));
        filters.append(&button);
    }
    filters
}

fn file_row(node: Node, folder: bool, tx: &mpsc::UnboundedSender<Action>) -> gtk::Box {
    let image = image_file(&node.mime, &extension(&node.name));
    let (kind, symbol) = if folder {
        ("folder", "folder")
    } else if image {
        ("image", "image")
    } else if node.mime.starts_with("text/html") {
        ("document", "html")
    } else {
        ("document", "pdf")
    };
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    row.add_css_class("ola-drive-file");
    row.add_css_class(kind);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let emblem = icon(symbol, 21);
    emblem.add_css_class("ola-drive-file-icon");
    line.append(&emblem);
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 3);
    labels.set_hexpand(true);
    let title = gtk::Label::builder()
        .label(&node.name)
        .xalign(0.)
        .ellipsize(pango::EllipsizeMode::Middle)
        .max_width_chars(24)
        .tooltip_text(&node.name)
        .build();
    title.add_css_class("ola-drive-file-name");
    labels.append(&title);
    if !node.date.is_empty() {
        let date = status_label(&node.date);
        date.add_css_class("ola-drive-date");
        labels.append(&date);
    }
    line.append(&labels);
    if folder {
        line.append(&action_button("进入", tx, Action::Folder(node)));
        row.append(&line);
        return row;
    }
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&action_button("打开", tx, Action::Open(node.clone())));
    if image {
        let insert = action_button("插入白板", tx, Action::Insert(node.clone()));
        insert.add_css_class("ola-primary");
        buttons.append(&insert);
    }
    buttons.append(&action_button("另存为", tx, Action::Download(node)));
    if image {
        row.append(&line);
        row.append(&buttons);
    } else {
        line.append(&buttons);
        row.append(&line);
    }
    row
}

fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn image_file(mime: &str, ext: &str) -> bool {
    mime.starts_with("image/")
        || matches!(ext, "png" | "jpg" | "jpeg" | "svg" | "webp" | "gif" | "bmp")
}

async fn download(dialog: &gtk::Window, binding: &str, file: DriveFile) -> Result<()> {
    let name = Path::new(&file.name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("资料");
    let chooser = gtk::FileDialog::builder()
        .title("下载云盘资料")
        .initial_name(name)
        .build();
    if let Ok(destination) = chooser.save_future(Some(dialog)).await {
        let account = binding.to_owned();
        blocking::unblock(move || verify_binding(&account)).await?;
        let path = destination.path().context("请选择本地保存位置")?;
        atomic_save_to_file_future(path, file.bytes).await?;
    }
    Ok(())
}

enum BoardSave {
    Cancelled,
    PickFolder(String),
    Saved,
}

async fn save_board(
    window: &RnAppWindow,
    binding: &str,
    folder: Option<String>,
    suggested_name: Option<&str>,
    allow_folder_picker: bool,
) -> Result<BoardSave> {
    let canvas = window.active_tab_canvas().context("请先打开板书")?;
    ensure!(!canvas.empty(), "请先写入或打开板书");
    let name = gtk::Entry::builder()
        .placeholder_text("文件名")
        .activates_default(true)
        .max_length(160)
        .build();
    let board_title = canvas.doc_title_display();
    name.set_text(suggested_name.unwrap_or(&board_title));
    let location = allow_folder_picker.then_some("我的云盘 / 我的白板");
    let dialog = adw::AlertDialog::new(Some("另存到云盘"), location);
    dialog.set_extra_child(Some(&name));
    dialog.add_response("cancel", "取消");
    if allow_folder_picker {
        dialog.add_response("folder", "选择位置");
    }
    dialog.add_response("save", "保存");
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("cancel");
    dialog.set_default_response(Some("save"));
    match dialog.choose_future(Some(window)).await.as_str() {
        "folder" => return Ok(BoardSave::PickFolder(name.text().trim().to_owned())),
        "save" => (),
        _ => return Ok(BoardSave::Cancelled),
    }
    let name = board_file_name(&name.text()).context("请输入有效的白板文件名")?;
    let receiver = canvas.engine_ref().save_as_rnote_bytes(name.clone());
    let bytes = receiver.await??;
    let binding = binding.to_owned();
    blocking::unblock(move || cloud().save_board(&binding, &name, folder.as_deref(), &bytes))
        .await?;
    Ok(BoardSave::Saved)
}

/// Return true when the document is visible outside the current cloud dialog.
async fn open_file(
    window: &RnAppWindow,
    parent: &gtk::Window,
    binding: &str,
    file: DriveFile,
    closed: &Cell<bool>,
) -> Result<bool> {
    let ext = extension(&file.name);
    if is_board_extension(&ext) {
        let board = replace_board(window, BoardChange::Import, async |canvas| {
            let flags = canvas
                .load_in_rnote_bytes(file.bytes, Option::<&Path>::None)
                .await?;
            let account = binding.to_owned();
            blocking::unblock(move || verify_binding(&account)).await?;
            if closed.get() {
                return Ok(None);
            }
            if let Some(title) = Path::new(&file.name).file_stem() {
                canvas.set_classroom_board_title(title.to_string_lossy().into_owned());
            }
            Ok(Some(flags))
        })
        .await?;
        return Ok(board.is_some());
    }
    if image_file(&file.mime, &ext) {
        let texture = gdk::Texture::from_bytes(&glib::Bytes::from_owned(file.bytes))?;
        let (_, body) = panel(parent, &file.name, 700, 550);
        let picture = gtk::Picture::for_paintable(&texture);
        picture.set_can_shrink(true);
        picture.set_vexpand(true);
        body.append(&picture);
        return Ok(false);
    }
    if file.mime.starts_with("text/html") || matches!(ext.as_str(), "htm" | "html") {
        // Reuse the sandbox and document policy of the previous classroom preview.
        // The system viewer receives a self-contained wrapper, never the raw HTML.
        let contents = sandboxed_html(&file.bytes);
        open_external(binding, "html".to_owned(), contents).await?;
        return Ok(true);
    }
    if file.mime.starts_with("text/") || matches!(ext.as_str(), "txt" | "md" | "csv") {
        let (_, body) = panel(parent, &file.name, 700, 520);
        let view = gtk::TextView::builder()
            .editable(false)
            .wrap_mode(gtk::WrapMode::WordChar)
            .build();
        view.buffer()
            .set_text(&String::from_utf8_lossy(&file.bytes));
        body.append(
            &gtk::ScrolledWindow::builder()
                .vexpand(true)
                .child(&view)
                .build(),
        );
        return Ok(false);
    }
    let ext = match ext.as_str() {
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "odt" | "odp" | "ods"
        | "mp3" | "mp4" | "wav" | "webm" => ext,
        _ if file.mime == "application/pdf" => "pdf".into(),
        _ => bail!("此格式可用「下载」保存原件"),
    };
    open_external(binding, ext, file.bytes).await?;
    Ok(true)
}

fn sandboxed_html(bytes: &[u8]) -> Vec<u8> {
    let html = String::from_utf8_lossy(bytes);
    let frame = format!(
        r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">{html}"#
    );
    let attribute = frame
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src 'self' about:; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'"><title>欧拉白板 · 资料预览</title><iframe sandbox title="教学资料" style="border:0;width:100%;height:96vh" srcdoc="{attribute}"></iframe>"#
    ).into_bytes()
}

async fn open_external(binding: &str, ext: String, bytes: Vec<u8>) -> Result<()> {
    let account = binding.to_owned();
    blocking::unblock(move || -> Result<()> {
        verify_binding(&account)?;
        let mut downloads = DOWNLOADS.lock().unwrap();
        if downloads
            .as_ref()
            .is_none_or(|(current, _)| current != &account)
        {
            *downloads = Some((
                account,
                tempfile::Builder::new()
                    .prefix("OlaWhiteboard-")
                    .tempdir()?,
            ));
        }
        let directory = &downloads.as_ref().context("无法获取临时目录")?.1;
        let path = directory
            .path()
            .join(format!("{}.{}", uuid::Uuid::new_v4(), ext));
        std::fs::write(&path, bytes)?;
        open::that(path).context("无法打开资料，请检查系统查看器")?;
        Ok(())
    })
    .await
}
