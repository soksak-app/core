//! Checks the window events of the frontend of the Tauri framework adapter (frontend.rs).

use soksak_host::framework::WindowEvent;

// contract: application.framework.window-events-are-port-events
#[test]
fn each_window_event_of_tauri_is_an_event_of_the_frontend() {
    let size = tauri::PhysicalSize::new(1, 2);
    let position = tauri::PhysicalPosition::new(3, 4);
    assert_eq!(
        soksak_host_tauriv2::window_event(&tauri::WindowEvent::Resized(size)),
        Some(WindowEvent::Resized)
    );
    assert_eq!(
        soksak_host_tauriv2::window_event(&tauri::WindowEvent::Moved(position)),
        Some(WindowEvent::Moved)
    );
    assert!(matches!(
        soksak_host_tauriv2::window_event(&tauri::WindowEvent::Focused(true)),
        Some(WindowEvent::Focused(true))
    ));
    assert!(matches!(
        soksak_host_tauriv2::window_event(&tauri::WindowEvent::Focused(false)),
        Some(WindowEvent::Focused(false))
    ));
    assert!(matches!(
        soksak_host_tauriv2::window_event(&tauri::WindowEvent::Destroyed),
        Some(WindowEvent::Destroyed)
    ));
}
