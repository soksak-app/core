//! The folder panel and the save panel of the Linux implementation: a GtkFileChooserNative, which shows the file chooser of the
//! desktop through the file chooser portal when GTK uses the portals and the file chooser dialog of GTK otherwise, modal and
//! transient for the X window of the GPUI window.
//!
//! GTK makes a dialog transient only for a GtkWindow, and the X window of a GPUI window belongs to the X connection of GPUI, so
//! the panel is transient for the GtkWindow that the native library makes on the foreign GdkWindow of that X window
//! (`DialogParent`, `sp_foreign_top_parent` of `foreign_top.h`), as wry does for the container of a web view
//! (`create_gtk_window` in `src/webkitgtk/mod.rs`).

use std::path::PathBuf;

use gtk::prelude::*;

use super::super::PanelAnswer;
use super::foreign_top::DialogParent;

/// Shows chooser modal for the GPUI window xid and returns at once; the response of the chooser gives answer the chosen file,
/// or `None` when the person cancels. The blocking `gtk_native_dialog_run` runs a nested GLib loop until the response, which runs
/// no source of the event loop of GPUI, so the windows would stop drawing and the tasks of GPUI would wait until the panel closed.
fn show(xid: u32, chooser: gtk::FileChooserNative, answer: PanelAnswer) {
    let parent = match DialogParent::new(xid) {
        Ok(parent) => parent,
        Err(error) => return answer(Err(error)),
    };
    chooser.set_transient_for(Some(parent.window()));
    chooser.set_modal(true);
    // GTK holds no reference of a native dialog while it shows, so the handler holds the chooser and its parent until the
    // response, and releases them there.
    let pending = std::cell::RefCell::new(Some((parent, chooser.clone(), answer)));
    chooser.connect_response(move |chooser, response| {
        // A native dialog gives one response for each show, and this chooser shows once.
        let Some((parent, _chooser, answer)) = pending.borrow_mut().take() else {
            return;
        };
        chooser.set_transient_for(None::<&gtk::Window>);
        let chosen = chosen(chooser, response);
        answer(parent.release().and(chosen));
    });
    chooser.show();
    // The dialog attached its sources to the main context outside a dispatch, so the next iteration queries them.
    super::main_context::wake();
}

/// The file that chooser chose with response, or `None` for a response other than the acceptance.
fn chosen(
    chooser: &gtk::FileChooserNative,
    response: gtk::ResponseType,
) -> Result<Option<PathBuf>, String> {
    if response != gtk::ResponseType::Accept {
        return Ok(None);
    }
    let file = chooser.file().ok_or("the panel chose no location")?;
    file.path()
        .map(Some)
        .ok_or_else(|| format!("the chosen location {} has no file path", file.uri()))
}

/// Shows the folder panel with title for the GPUI window xid; the panel gives answer the chosen folder.
pub(super) fn choose_folder(xid: u32, title: &str, answer: PanelAnswer) {
    let chooser = gtk::FileChooserNative::new(
        Some(title),
        None::<&gtk::Window>,
        gtk::FileChooserAction::SelectFolder,
        None,
        None,
    );
    chooser.set_create_folders(true);
    show(xid, chooser, answer);
}

/// Shows the save panel with name in directory for the GPUI window xid; the panel gives answer the chosen path. The panel asks
/// before it chooses an existing file, as the save panel of macOS does.
pub(super) fn save_file(xid: u32, name: &str, directory: Option<PathBuf>, answer: PanelAnswer) {
    let chooser = gtk::FileChooserNative::new(
        None,
        None::<&gtk::Window>,
        gtk::FileChooserAction::Save,
        None,
        None,
    );
    chooser.set_do_overwrite_confirmation(true);
    chooser.set_create_folders(true);
    chooser.set_current_name(name);
    if let Some(directory) = directory
        && !chooser.set_current_folder(&directory)
    {
        return answer(Err(format!(
            "the save panel does not open the folder {}",
            directory.display()
        )));
    }
    show(xid, chooser, answer);
}
