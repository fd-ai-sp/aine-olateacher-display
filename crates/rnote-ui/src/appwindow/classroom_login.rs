use super::classroom::{chrome, drawer_heading};
use super::classroom_chrome::clear;
use super::classroom_cloud::{call, clear_downloads, show_drive, status_label};
use super::classroom_tools::ResourcePanel;
use crate::RnAppWindow;
use adw::prelude::*;
use anyhow::{Context, Result, ensure};
use gtk4::{self as gtk, cairo, gdk_pixbuf, glib};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

pub(super) fn show_connection(window: &RnAppWindow) {
    let Some(chrome) = chrome(window) else { return };
    let large = window
        .overlays()
        .toolbar_overlay()
        .has_css_class("ola-large-screen");
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("ola-popup-card");
    card.add_css_class("ola-login-card");
    card.append(&drawer_heading(window, "课堂连接", Some("欧拉老师云盘")));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.append(&status_label("正在读取课堂账号…"));
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&body)
        .build();
    card.append(&scroll);
    if !chrome.open_resource(ResourcePanel::Connection, &card) {
        return;
    }
    let window = window.downgrade();
    glib::spawn_future_local(async move {
        let account = call("cloudStatus", Value::Null).await;
        let Some(window) = window.upgrade().filter(|_| card.parent().is_some()) else {
            return;
        };
        clear(&body);
        match account {
            Ok(account) if account.is_null() => login(&window, &card, &body, large),
            Ok(account) => show_account(&window, &card, &body, account),
            Err(error) => body.append(&status_label(&error.to_string())),
        }
    });
}

fn show_account(window: &RnAppWindow, card: &gtk::Box, body: &gtk::Box, account: Value) {
    if let Some(chrome) = chrome(window) {
        chrome.set_connected(true);
    }
    let name = account["name"].as_str().unwrap_or("当前老师");
    let platform = account["platform"].as_str().unwrap_or("");
    let details = gtk::Box::new(gtk::Orientation::Vertical, 5);
    details.add_css_class("ola-account-card");
    let identity = status_label(name);
    identity.add_css_class("ola-account-name");
    details.append(&identity);
    if let Some(account) = account["account"].as_str() {
        details.append(&status_label(&format!("账号 {account}")));
    }
    if !platform.is_empty() {
        details.append(&status_label(&format!("所属平台 {platform}")));
    }
    details.append(&status_label("已绑定我的云盘"));
    body.append(&details);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    let drive = gtk::Button::with_label("打开我的云盘");
    drive.add_css_class("ola-primary");
    actions.append(&drive);
    drive.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| {
            if let Some(chrome) = chrome(&window) {
                chrome.close_resource(ResourcePanel::Connection);
            }
            show_drive(&window);
        }
    ));
    let logout = gtk::Button::with_label("退出登录");
    actions.append(&logout);
    body.append(&actions);
    logout.connect_clicked(glib::clone!(
        #[weak]
        card,
        #[weak]
        window,
        move |button| {
            button.set_sensitive(false);
            let binding = account["binding"].clone();
            glib::spawn_future_local(async move {
                let result = call("cloudLogout", json!({ "binding": binding })).await;
                if let Some(chrome) = chrome(&window).filter(|_| card.parent().is_some()) {
                    chrome.close_resource(ResourcePanel::Connection);
                }
                match result {
                    Ok(_) => {
                        clear_downloads(binding.as_str());
                        if let Some(chrome) = chrome(&window) {
                            chrome.set_connected(false);
                        }
                        window
                            .overlays()
                            .dispatch_toast_text("已退出课堂账号", None);
                    }
                    Err(error) => {
                        window.overlays().dispatch_toast_error(&error.to_string());
                    }
                }
            });
        }
    ));
}

struct LoginAttempt {
    id: String,
    closed: Cell<bool>,
    ready: Cell<bool>,
    finished: Cell<bool>,
}

fn login(window: &RnAppWindow, card: &gtk::Box, body: &gtk::Box, large: bool) {
    if let Some(chrome) = chrome(window) {
        chrome.set_connected(false);
    }
    let attempt = Rc::new(LoginAttempt {
        id: uuid::Uuid::new_v4().to_string(),
        closed: Cell::new(false),
        ready: Cell::new(false),
        finished: Cell::new(false),
    });
    // Close, Escape and tool changes all detach the floating panel from the dock.
    card.connect_parent_notify({
        let attempt = attempt.clone();
        move |card| {
            if card.parent().is_some() {
                return;
            }
            attempt.closed.set(true);
            if !attempt.finished.get() {
                let id = attempt.id.clone();
                glib::spawn_future_local(async move {
                    let _ = call("cloudCancel", json!({ "requestId": id })).await;
                });
            }
        }
    });

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_hexpand(true);
    switcher.add_css_class("ola-login-tabs");
    body.append(&switcher);
    let qr = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
    tile.set_halign(gtk::Align::Center);
    tile.add_css_class("ola-login-qr");
    qr.append(&tile);
    let status = gtk::Label::new(Some("正在连接欧拉云端…"));
    status.set_wrap(true);
    status.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    status.set_max_width_chars(24);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status.set_lines(2);
    status.connect_label_notify(|label| label.set_tooltip_text(Some(&label.label())));
    status.set_justify(gtk::Justification::Center);
    status.add_css_class("ola-login-caption");
    qr.append(&status);
    stack.add_titled(&qr, Some("qr"), "扫码登录");
    stack.add_titled(&password_form(attempt.clone()), Some("user"), "用户名登录");
    body.append(&stack);

    let restart = gtk::Button::with_label("重新连接");
    restart.set_visible(false);
    restart.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| show_connection(&window)
    ));
    body.append(&restart);

    let card = card.downgrade();
    let body = body.clone();
    let window = window.downgrade();
    glib::spawn_future_local(async move {
        if attempt.closed.get() {
            return;
        }
        let result = call("cloudStart", json!({ "requestId": attempt.id })).await;
        if attempt.closed.get() {
            let _ = call("cloudCancel", json!({ "requestId": attempt.id })).await;
            return;
        }
        let info = match result {
            Ok(info) => info,
            Err(error) => {
                status.set_text(&error.to_string());
                restart.set_visible(true);
                return;
            }
        };
        attempt.ready.set(true);
        status.set_text("用欧拉老师移动端扫码");
        if let Ok(image) = qr_image(&info, if large { 196 } else { 184 }) {
            tile.append(&image);
        }

        let interval = info["interval"].as_u64().unwrap_or(2);
        let deadline =
            Instant::now() + Duration::from_secs(info["expiresIn"].as_u64().unwrap_or(300));
        let mut delay = interval;
        while !attempt.closed.get() && Instant::now() < deadline {
            glib::timeout_future(Duration::from_secs(delay)).await;
            if attempt.closed.get() {
                return;
            }
            let outcome = call("cloudPoll", json!({ "requestId": attempt.id })).await;
            if attempt.closed.get() {
                return;
            }
            match outcome {
                Ok(reply) if reply["status"] == "approved" => {
                    attempt.finished.set(true);
                    if let (Some(window), Some(card)) = (window.upgrade(), card.upgrade()) {
                        clear(&body);
                        show_account(&window, &card, &body, reply["account"].clone());
                        window.overlays().dispatch_toast_text("白板已登录", None);
                    }
                    return;
                }
                Ok(reply) => {
                    delay = if reply["status"] == "slow_down" {
                        2 * interval
                    } else {
                        interval
                    }
                }
                Err(error) => {
                    attempt.ready.set(false);
                    status.set_text(&error.to_string());
                    restart.set_visible(true);
                    return;
                }
            }
        }
        attempt.ready.set(false);
        if !attempt.closed.get() {
            status.set_text("登录请求已过期，请重新连接。");
            restart.set_visible(true);
        }
    });
}

fn qr_image(info: &Value, side: i32) -> Result<gtk::DrawingArea> {
    let size = info["size"].as_u64().context("二维码无尺寸")?;
    let path = info["path"].as_str().context("二维码无内容")?;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" shape-rendering="crispEdges"><rect width="{size}" height="{size}" fill="white"/><path fill="black" d="{path}"/></svg>"#
    );
    let loader = gdk_pixbuf::PixbufLoader::with_type("svg")?;
    loader.write(svg.as_bytes())?;
    loader.close()?;
    let pixels = loader.pixbuf().context("无法读取二维码")?;
    let image = gtk::DrawingArea::builder()
        .content_width(side)
        .content_height(side)
        .accessible_role(gtk::AccessibleRole::Img)
        .build();
    image.update_property(&[gtk::accessible::Property::Label("课堂登录二维码")]);
    image.set_draw_func(move |area, cr, width, height| {
        let scale = area
            .native()
            .and_then(|native| native.surface())
            .map_or_else(|| f64::from(area.scale_factor()), |surface| surface.scale());
        let modules = f64::from(pixels.width());
        // Each QR module must occupy an integer number of physical pixels, including on HiDPI.
        let module_pixels = (f64::from(width.min(height)) * scale / modules)
            .floor()
            .max(1.);
        let side = modules * module_pixels;
        let offset = |length| ((f64::from(length) * scale - side) / 2.).floor() / scale;
        cr.translate(offset(width), offset(height));
        cr.scale(module_pixels / scale, module_pixels / scale);
        cr.set_source_pixbuf(&pixels, 0., 0.);
        cr.source().set_filter(cairo::Filter::Nearest);
        cr.set_antialias(cairo::Antialias::None);
        cr.rectangle(0., 0., modules, modules);
        let _ = cr.fill();
    });
    Ok(image)
}

fn login_field(title: &str, field: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let label = status_label(title);
    label.add_css_class("ola-login-field-label");
    row.append(&label);
    row.append(field);
    field
        .as_ref()
        .update_property(&[gtk::accessible::Property::Label(title)]);
    row
}

fn login_error(status: &gtk::Label, message: &str) {
    status.add_css_class("error");
    status.set_text(message);
}

fn password_form(attempt: Rc<LoginAttempt>) -> gtk::Box {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 7);
    body.add_css_class("ola-password-form");
    let username = gtk::Entry::builder().max_length(45).build();
    let password = gtk::PasswordEntry::new();
    let platforms = gtk::DropDown::from_strings(&[]);
    let platform_field = login_field("所属平台", &platforms);
    platform_field.set_visible(false);
    let status = status_label("");
    status.add_css_class("ola-login-status");
    status.set_visible(false);
    status.connect_notify_local(Some("label"), |label, _| {
        label.set_visible(!label.text().is_empty());
    });
    let submit = gtk::Button::with_label("登录");
    submit.add_css_class("ola-login-submit");
    body.append(&login_field("用户名", &username));
    body.append(&login_field("密码", &password));
    body.append(&platform_field);
    body.append(&status);
    body.append(&submit);

    username.connect_activate(glib::clone!(
        #[weak]
        submit,
        move |_| submit.emit_clicked()
    ));
    password.connect_activate(glib::clone!(
        #[weak]
        submit,
        move |_| submit.emit_clicked()
    ));

    let discovered = Rc::new(RefCell::new(Vec::<Value>::new()));
    username.connect_changed(glib::clone!(
        #[weak]
        platform_field,
        #[weak]
        status,
        #[strong]
        discovered,
        move |_| {
            discovered.borrow_mut().clear();
            platform_field.set_visible(false);
            status.set_text("");
        }
    ));
    password.connect_changed(glib::clone!(
        #[weak]
        status,
        move |_| {
            status.set_text("");
        }
    ));
    submit.connect_clicked(glib::clone!(
        #[weak]
        username,
        #[weak]
        password,
        #[weak]
        platforms,
        #[weak]
        platform_field,
        #[weak]
        status,
        move |button| {
            if !button.is_sensitive() {
                return;
            }
            if !attempt.ready.get() {
                login_error(&status, "连接尚未就绪，请稍后重试或重新连接。");
                return;
            }
            let user = username.text().trim().to_owned();
            let secret = password.text().to_string();
            if user.is_empty() || secret.is_empty() || secret.len() > 4096 {
                login_error(&status, "请填写有效的用户名和密码。");
                return;
            }
            status.remove_css_class("error");
            status.set_text("");
            let button = button.clone();
            let attempt = attempt.clone();
            let discovered = discovered.clone();
            username.set_sensitive(false);
            password.set_sensitive(false);
            button.set_sensitive(false);
            glib::spawn_future_local(async move {
                let outcome: Result<()> = async {
                    if discovered.borrow().is_empty() {
                        let list = call(
                            "cloudPlatforms",
                            json!({ "requestId": attempt.id, "username": user }),
                        )
                        .await?;
                        if attempt.closed.get() {
                            return Ok(());
                        }
                        let choices = list.as_array().context("账号目录响应无效")?;
                        ensure!(!choices.is_empty(), "请核对用户名和密码");
                        let labels: Vec<_> = choices
                            .iter()
                            .map(|row| row["platformName"].as_str().unwrap_or("所属平台"))
                            .collect();
                        platforms.set_model(Some(&gtk::StringList::new(&labels)));
                        discovered.replace(choices.clone());
                        if choices.len() > 1 {
                            platform_field.set_visible(true);
                            platforms.grab_focus();
                            return Ok(());
                        }
                    }
                    let choice = discovered
                        .borrow()
                        .get(platforms.selected() as usize)
                        .cloned()
                        .context("请选择所属平台")?;
                    let reply = call("cloudAuthorize", json!({
                        "requestId": attempt.id, "username": user, "password": secret,
                        "loginDomainId": choice["loginDomainId"], "tenantId": choice["tenantId"],
                        "platform": choice["platformName"],
                    })).await?;
                    if attempt.closed.get() {
                        return Ok(());
                    }
                    password.set_text("");
                    match reply["status"].as_str() {
                        Some("approved") => status.set_text("正在确认授权…"),
                        Some("passwordChangeRequired") => {
                            status.set_text("请先修改初始密码，或使用欧拉老师移动端扫码。")
                        }
                        _ => anyhow::bail!("账号授权未完成，请重试"),
                    }
                    Ok(())
                }
                .await;
                if attempt.closed.get() {
                    return;
                }
                if let Err(error) = outcome {
                    login_error(&status, &error.to_string());
                }
                username.set_sensitive(true);
                password.set_sensitive(true);
                button.set_sensitive(true);
            });
        }
    ));
    body
}
