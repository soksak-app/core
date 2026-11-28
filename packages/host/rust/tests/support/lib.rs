//! Test support of the soksak Rust host. The host tests and the application tests of the Tauri host declare this crate as a
//! dev-dependency, so each test binary links one copy of the fixtures.

/// The framework and the menu of the host, which the fixture framework names through these paths.
pub mod framework {
    pub use soksak_host::framework::*;
}
pub mod menu {
    pub use soksak_host::menu::*;
}

pub mod child;
pub mod crash_child;
pub mod drawing;
pub mod endpoint_case;
pub mod folder;
pub mod main_thread;
pub mod records;
pub mod sidecar_recorder;
pub mod surface_fixture;
pub mod tier_service;
pub mod wire_replay;

/// The fixture framework of the tests (src/framework.rs).
#[path = "framework.rs"]
pub mod test_framework;

/// The endpoint client and the platform fixtures of the tests (src/platform/platform.rs).
#[path = "platform/platform.rs"]
pub mod platform;
pub use platform as endpoint_client;

#[path = "platform/native_event.rs"]
pub mod native_event;

#[path = "platform/darwin/stall_watch.rs"]
pub mod stall_watch;
#[path = "platform/darwin/view_binary.rs"]
pub mod view_binary;
#[path = "platform/darwin/window_close_layout.rs"]
pub mod window_close_layout;
