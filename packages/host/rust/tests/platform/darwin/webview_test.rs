//! The surface hosts and the file drop of the macOS module (src/platform/darwin/webview.rs) against the native library on real
//! windows.

use soksak_host_test_support::platform::surface_drawing::{
    close_window, create_main_window, release_pool,
};

use crate::titled_window::TitledWindow;

// A window without a window composition, which holds no main web view, makes no surface host and answers an error, and a window
// with its main web view makes surface hosts and receives file drops in its composition.
// contract: platform.darwin.surfaces-need-a-window-composition
pub fn surfaces_need_a_window_composition() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let bare = TitledWindow::new()?;
    let refused = platform.create_surface(bare.handle());
    if refused != Err("the window has no registered main webview".to_string()) {
        return Err(format!(
            "a window without a composition answered {refused:?}"
        ));
    }
    drop(bare);
    let (window, main) = create_main_window(400.0, 300.0, "main-page.html")?;
    let checked = release_pool(|| -> Result<(), String> {
        let surface = platform.create_surface(window.address())?;
        platform.close_surface(surface)?;
        platform.file_drop(main as usize, Box::new(|_| {}))
    });
    close_window(window)?;
    checked
}
