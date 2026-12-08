//! Test support of the soksak Rust host. The host tests and the application tests of the Tauri host declare this crate as a
//! dev-dependency, so each test binary links one copy of the fixtures.

/// The framework and the menu of the host, which the fixture framework names through these paths.
pub mod framework {
    pub use soksak_host::framework::*;
}
/// The platform interface of the host, under the path that the host names it in its own unit tests (framework.rs).
pub mod host_platform {
    pub use soksak_host::platform::*;
}
pub mod menu {
    pub use soksak_host::menu::*;
}
/// The frame counters of a window, which a fixture window that the host draws holds.
pub mod window_frames {
    pub use soksak_host::window_frames::*;
}

pub mod child;
pub use platform::crash_child;
pub mod drawing;
pub mod endpoint_case;
/// The file URL of a local path, which the sok tests write in a registry (packages/sok/rust/tests/support/file_url.rs), as the
/// Go host tests take FileURL of the sok test support.
#[path = "../../../../sok/rust/tests/support/file_url.rs"]
pub mod file_url;
pub mod folder;
pub mod main_thread;
pub mod records;
pub mod setup;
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

/// The system calls of the tests (system/platform/platform.rs).
#[path = "system/platform/platform.rs"]
pub mod test_system;
pub use platform as endpoint_client;

#[path = "platform/native_event.rs"]
pub mod native_event;

/// The image frames of the envelope tests: the token of the platform kind and the transfer image that comes with it.
#[path = "platform/image_frame.rs"]
pub mod image_frame;
