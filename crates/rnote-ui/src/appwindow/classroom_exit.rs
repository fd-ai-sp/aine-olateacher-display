use super::classroom_chrome::icon;
use crate::{RnAppWindow, RnCanvas, RnCanvasWrapper, dialogs};
use adw::prelude::*;
use futures::channel::oneshot;
use gtk4::{self as gtk, glib, pango};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
enum SaveChoice {
    Cancel,
    Discard,
    Save,
}

#[derive(Clone, Copy)]
pub(super) enum BoardChange {
    Open,
    Import,
    New,
    Exit,
}

impl BoardChange {
    fn prompt(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Open => ("打开板书", "folder", "保存并打开"),
            Self::Import => ("导入板书", "folder", "保存并导入"),
            Self::New => ("新建板书", "plus", "保存并新建"),
            Self::Exit => ("退出欧拉白板", "exit", "保存并退出"),
        }
    }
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
    if confirm_save(window, &documents, BoardChange::Exit).await {
        window.close_force();
    } else {
        window.imp().close_in_progress.set(false);
    }
}

/// Prompt only for dirty boards, and proceed after a successful save or explicit discard.
pub(super) async fn confirm_save(
    window: &RnAppWindow,
    documents: &[RnCanvas],
    change: BoardChange,
) -> bool {
    if documents.is_empty() {
        return true;
    }
    match ask(window, documents, change).await {
        SaveChoice::Cancel => false,
        SaveChoice::Discard => true,
        SaveChoice::Save => {
            // Keep the board and its tools from accepting edits while its snapshot is written.
            let content = window.overview();
            content.set_sensitive(false);
            let saved = save_documents(window, documents).await;
            content.set_sensitive(true);
            saved
        }
    }
}

async fn ask(window: &RnAppWindow, documents: &[RnCanvas], change: BoardChange) -> SaveChoice {
    let (title_text, symbol, save_text) = change.prompt();
    let dialog = adw::Dialog::builder()
        .title(title_text)
        .content_width(400)
        .build();
    dialog.add_css_class("ola-exit-dialog");
    let card = gtk::Box::new(gtk::Orientation::Vertical, 13);
    card.add_css_class("ola-exit-card");

    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let badge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    badge.add_css_class("ola-exit-badge");
    badge.append(&icon(symbol, 26));
    heading.append(&badge);
    let title = gtk::Label::new(Some(title_text));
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
    let picked = Rc::new(Cell::new(SaveChoice::Cancel));
    for (label, style, choice) in [
        ("取消", "ola-exit-cancel", SaveChoice::Cancel),
        ("不保存", "ola-exit-discard", SaveChoice::Discard),
        (save_text, "ola-exit-save", SaveChoice::Save),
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
    receive.await.unwrap_or(SaveChoice::Cancel)
}

async fn save_documents(window: &RnAppWindow, documents: &[RnCanvas]) -> bool {
    for canvas in documents {
        if let Some(file) = canvas.output_file() {
            window.overlays().progressbar_start_pulsing();
            let result = canvas.save_document_to_file(&file).await;
            window.overlays().progressbar_finish();
            match result {
                Ok(true) => (),
                Ok(false) => return false,
                Err(error) => {
                    tracing::error!(%error, "Saving board before switching or exiting failed");
                    window.overlays().dispatch_toast_error("保存板书失败");
                    return false;
                }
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
