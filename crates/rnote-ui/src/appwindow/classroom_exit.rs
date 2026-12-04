use super::classroom_chrome::icon;
use crate::{RnAppWindow, RnCanvas, RnCanvasWrapper, dialogs};
use adw::prelude::*;
use futures::channel::oneshot;
use gtk4::{self as gtk, glib, pango};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
enum ExitChoice {
    Cancel,
    Discard,
    Save,
}

pub(super) async fn confirm_close(window: &RnAppWindow) {
    use adw::subclass::prelude::ObjectSubclassIsExt;

    if window.imp().close_in_progress.replace(true) {
        return;
    }
    let documents: Vec<_> = window
        .tabs_snapshot()
        .into_iter()
        .filter_map(|tab| {
            let canvas = tab.child().downcast::<RnCanvasWrapper>().ok()?.canvas();
            canvas.unsaved_changes().then_some(canvas)
        })
        .collect();
    let close = if documents.is_empty() {
        true
    } else {
        match ask(window, &documents).await {
            ExitChoice::Cancel => false,
            ExitChoice::Discard => true,
            ExitChoice::Save => save_documents(window, &documents).await,
        }
    };
    if close {
        window.close_force();
    } else {
        window.imp().close_in_progress.set(false);
    }
}

async fn ask(window: &RnAppWindow, documents: &[RnCanvas]) -> ExitChoice {
    let dialog = adw::Dialog::builder()
        .title("退出欧拉白板")
        .content_width(400)
        .build();
    dialog.add_css_class("ola-exit-dialog");
    let card = gtk::Box::new(gtk::Orientation::Vertical, 13);
    card.add_css_class("ola-exit-card");

    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let badge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    badge.add_css_class("ola-exit-badge");
    badge.append(&icon("exit", 26));
    heading.append(&badge);
    let title = gtk::Label::new(Some("退出欧拉白板"));
    title.add_css_class("ola-exit-title");
    heading.append(&title);
    card.append(&heading);

    let note = gtk::Label::new(Some(if documents.len() == 1 {
        "当前板书有未保存的改动。"
    } else {
        "以下板书有未保存的改动。"
    }));
    note.add_css_class("ola-exit-note");
    note.set_xalign(0.0);
    note.set_wrap(true);
    card.append(&note);

    let list = gtk::Box::new(gtk::Orientation::Vertical, 5);
    for canvas in documents {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("ola-exit-document");
        row.append(&icon("pdf", 17));
        let name = canvas
            .output_file()
            .and_then(|file| file.basename())
            .map_or_else(
                || canvas.doc_title_display(),
                |name| name.to_string_lossy().into_owned(),
            );
        let label = gtk::Label::new(Some(&name));
        label.set_ellipsize(pango::EllipsizeMode::Middle);
        row.append(&label);
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .max_content_height(148)
        .propagate_natural_height(true)
        .build();
    card.append(&scroller);

    let choices = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    choices.set_homogeneous(true);
    let picked = Rc::new(Cell::new(ExitChoice::Cancel));
    for (label, style, choice) in [
        ("取消", "ola-exit-cancel", ExitChoice::Cancel),
        ("不保存", "ola-exit-discard", ExitChoice::Discard),
        ("保存并退出", "ola-exit-save", ExitChoice::Save),
    ] {
        let button = gtk::Button::with_label(label);
        button.add_css_class(style);
        button.connect_clicked(glib::clone!(
            #[weak]
            dialog,
            #[strong]
            picked,
            move |_| {
                picked.set(choice);
                dialog.close();
            }
        ));
        choices.append(&button);
    }
    card.append(&choices);
    dialog.set_child(Some(&card));
    let (send, receive) = oneshot::channel();
    let send = Cell::new(Some(send));
    dialog.connect_closed(move |_| {
        if let Some(send) = send.take() {
            let _ = send.send(picked.get());
        }
    });
    dialog.present(Some(window));
    receive.await.unwrap_or(ExitChoice::Cancel)
}

async fn save_documents(window: &RnAppWindow, documents: &[RnCanvas]) -> bool {
    for canvas in documents {
        if let Some(file) = canvas.output_file() {
            window.overlays().progressbar_start_pulsing();
            let result = canvas.save_document_to_file(&file).await;
            window.overlays().progressbar_finish();
            if let Err(error) = result {
                tracing::error!(%error, "Saving board before exit failed");
                window.overlays().dispatch_toast_error("保存板书失败");
                return false;
            }
        } else {
            dialogs::export::dialog_save_doc_as(window, canvas).await;
        }
        if canvas.unsaved_changes() {
            return false;
        }
    }
    !window.tabs_any_unsaved_changes()
}
