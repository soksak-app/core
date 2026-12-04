//! The folder panel and the save panel of the Linux implementation: a GtkFileChooserNative, which shows the file chooser of the
//! desktop through the file chooser portal when GTK uses the portals and the file chooser dialog of GTK otherwise, modal and
//! transient for the X window of the GPUI window.
//!
//! GTK makes a dialog transient for a GtkWindow only: it sets WM_TRANSIENT_FOR of its own dialog to the GdkWindow of that window,
//! and it gives the portal the X window id of that GdkWindow (`gtk_window_export_handle`). The X window of a GPUI window belongs
//! to the X connection of GPUI, so the panel makes a GtkWindow whose GdkWindow is the foreign GdkWindow of that X window, as wry
//! does for the container of a web view (`create_gtk_window` in `src/webkitgtk/mod.rs`). That GtkWindow is never shown, and the
//! panel releases it without destroying its GdkWindow, because GDK destroys a foreign window by sending it the request to close.

use std::path::PathBuf;

use gtk::glib::translate::{FromGlibPtrFull as _, ToGlibPtr as _};
use gtk::prelude::*;

/// The parent of a panel: a GtkWindow realized on the foreign GdkWindow of the X window of a GPUI window.
struct Parent {
    window: gtk::Window,
    foreign: gtk::gdk::Window,
}

impl Parent {
    fn new(xid: u32) -> Result<Self, String> {
        let display = gtk::gdk::Display::default()
            .ok_or("GDK has no default display")?
            .downcast::<gdkx11::X11Display>()
            .map_err(|_| "the default display of GDK is not an X11 display".to_string())?;
        // SAFETY: the display is a live X11 display of GDK; the call returns a new reference, or NULL when the X window does not
        // exist.
        let foreign = unsafe {
            gdkx11::ffi::gdk_x11_window_foreign_new_for_display(
                display.to_glib_none().0,
                std::os::raw::c_ulong::from(xid),
            )
        };
        if foreign.is_null() {
            return Err(format!("X window {xid} does not exist"));
        }
        // SAFETY: the pointer is the new reference that the call returned.
        let foreign = unsafe { gtk::gdk::Window::from_glib_full(foreign) };
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        // The widget takes a reference of its GdkWindow, which the release gives back (Drop).
        window.set_window(foreign.clone());
        window.set_realized(true);
        Ok(Self { window, foreign })
    }
}

impl Drop for Parent {
    /// Releases the GtkWindow without its GdkWindow: a GtkWindow that is not realized destroys no GdkWindow, and the reference of
    /// the GdkWindow that the widget held is released here.
    fn drop(&mut self) {
        self.window.set_realized(false);
        // SAFETY: NULL clears the window of the widget, which drops no reference, so the reference that `set_window` gave the
        // widget is released once here; the panel holds its own reference in `foreign`. The widget is not realized, so its
        // destruction unrealizes nothing.
        unsafe {
            gtk::ffi::gtk_widget_set_window(
                self.window.upcast_ref::<gtk::Widget>().to_glib_none().0,
                std::ptr::null_mut(),
            );
            gtk::glib::gobject_ffi::g_object_unref(self.foreign.as_ptr().cast());
            self.window.destroy();
        }
    }
}

/// Runs chooser modal for the GPUI window xid and returns the chosen file, or `None` when the person cancels.
fn run(xid: u32, chooser: &gtk::FileChooserNative) -> Result<Option<PathBuf>, String> {
    let parent = Parent::new(xid)?;
    chooser.set_transient_for(Some(&parent.window));
    chooser.set_modal(true);
    let response = chooser.run();
    chooser.set_transient_for(None::<&gtk::Window>);
    drop(parent);
    if response != gtk::ResponseType::Accept {
        return Ok(None);
    }
    let file = chooser.file().ok_or("the panel chose no location")?;
    file.path()
        .map(Some)
        .ok_or_else(|| format!("the chosen location {} has no file path", file.uri()))
}

/// Shows the folder panel with title for the GPUI window xid and returns the chosen folder.
pub(super) fn choose_folder(xid: u32, title: &str) -> Result<Option<PathBuf>, String> {
    let chooser = gtk::FileChooserNative::new(
        Some(title),
        None::<&gtk::Window>,
        gtk::FileChooserAction::SelectFolder,
        None,
        None,
    );
    chooser.set_create_folders(true);
    run(xid, &chooser)
}

/// Shows the save panel with name in directory for the GPUI window xid and returns the chosen path. The panel asks before it
/// chooses an existing file, as the save panel of macOS does.
pub(super) fn save_file(
    xid: u32,
    name: &str,
    directory: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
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
        return Err(format!(
            "the save panel does not open the folder {}",
            directory.display()
        ));
    }
    run(xid, &chooser)
}
