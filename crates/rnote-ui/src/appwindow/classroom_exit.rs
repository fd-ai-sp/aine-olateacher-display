use super::classroom_chrome::icon;
use crate::filetype::board_file_name;
use crate::{RnAppWindow, RnCanvas, dialogs};
use adw::prelude::*;
use futures::channel::oneshot;
use gtk4::{self as gtk, glib};
use std::{cell::Cell, rc::Rc, time::Duration};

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
}

impl BoardChange {
    fn prompt(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Open => ("打开板书", "folder", "保存并打开"),
            Self::Import => ("导入板书", "folder", "保存并导入"),
            Self::New => ("新建板书", "plus", "保存并新建"),
        }
    }
}

pub(super) async fn confirm_close(window: &RnAppWindow) {
    use adw::subclass::prelude::ObjectSubclassIsExt;

    if window.imp().close_in_progress.replace(true) {
        return;
    }
    let content = window.overview();
    content.set_sensitive(false);
    let saved = async {
        if let Some(canvas) = window.active_tab_canvas() {
            // An in-flight save may only contain an earlier revision of the board.
            while !canvas.save_default_board().await? {
                glib::timeout_future(Duration::from_millis(40)).await;
            }
        }
        Ok::<_, anyhow::Error>(())
    }
    .await;
    match saved {
        Ok(()) => window.close_force(),
        Err(error) => {
            tracing::error!(%error, "Saving the portable board before exiting failed");
            content.set_sensitive(true);
            window.imp().close_in_progress.set(false);
            window
                .overlays()
                .dispatch_toast_error("保存板书失败，请检查便携目录后重试");
        }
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
    let (choice, names) = ask(window, documents, change).await;
    match choice {
        SaveChoice::Cancel => false,
        SaveChoice::Discard => true,
        SaveChoice::Save => {
            // Keep the board and its tools from accepting edits while its snapshot is written.
            let content = window.overview();
            content.set_sensitive(false);
            let saved = save_documents(window, documents, &names).await;
            content.set_sensitive(true);
            saved
        }
    }
}

async fn ask(
    window: &RnAppWindow,
    documents: &[RnCanvas],
    change: BoardChange,
) -> (SaveChoice, Vec<String>) {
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
    let mut names = Vec::with_capacity(documents.len());
    for canvas in documents {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("ola-exit-document");
        row.append(&icon("pdf", 17));
        let name = gtk::Entry::builder()
            .text(canvas.doc_title_display())
            .placeholder_text("板书标题")
            .hexpand(true)
            .activates_default(true)
            .max_length(160)
            .build();
        name.update_property(&[gtk::accessible::Property::Label("板书标题")]);
        row.append(&name);
        names.push(name);
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .max_content_height(148)
        .propagate_natural_height(true)
        .build();
    card.append(&scroller);
    let error = gtk::Label::new(Some("请输入有效的板书标题"));
    error.set_xalign(0.);
    error.add_css_class("error");
    error.set_visible(false);
    card.append(&error);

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
        if matches!(choice, SaveChoice::Save) {
            dialog.set_default_widget(Some(&button));
        }
        button.connect_clicked(glib::clone!(
            #[weak]
            dialog,
            #[weak]
            error,
            #[strong]
            picked,
            #[strong]
            names,
            move |_| {
                if matches!(choice, SaveChoice::Save)
                    && let Some(name) = names
                        .iter()
                        .find(|name| board_file_name(&name.text()).is_none())
                {
                    error.set_visible(true);
                    name.grab_focus();
                    return;
                }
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
    let choice = receive.await.unwrap_or(SaveChoice::Cancel);
    let names = names
        .iter()
        .filter_map(|name| board_file_name(&name.text()))
        .collect();
    (choice, names)
}

async fn save_documents(window: &RnAppWindow, documents: &[RnCanvas], names: &[String]) -> bool {
    for (canvas, name) in documents.iter().zip(names) {
        // Changing the title uses Save As so the original file is kept.
        if let Some(file) = canvas.output_file().filter(|file| {
            file.basename()
                .and_then(|basename| board_file_name(&basename.to_string_lossy()))
                .is_some_and(|current| current.eq_ignore_ascii_case(name))
        }) {
            window.overlays().progressbar_start_pulsing();
            let result = canvas.save_document_to_file(&file).await;
            window.overlays().progressbar_finish();
            match result {
                Ok(true) => (),
                Ok(false) => return false,
                Err(error) => {
                    tracing::error!(%error, "Saving board before switching failed");
                    window.overlays().dispatch_toast_error("保存板书失败");
                    return false;
                }
            }
        } else {
            dialogs::export::dialog_save_doc_as_with_name(window, canvas, Some(name)).await;
        }
        if canvas.unsaved_changes() {
            return false;
        }
    }
    !window.tabs_any_unsaved_changes()
}
