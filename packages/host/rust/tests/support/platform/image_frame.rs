//! The image frames of the envelope tests: the implementation of the operating system, which names the token of its kind and the
//! transfer image that comes with it (docs/spec/sidecars.md#image-envelope).

#[cfg(target_os = "macos")]
#[path = "darwin/image_frame.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/image_frame.rs"]
mod implementation;

#[cfg(windows)]
#[path = "windows/image_frame.rs"]
mod implementation;

pub use implementation::*;

/// The line of the record that states the cause of a refused token, for the frame identity `generation=<g> raster=<r>` and the
/// sequence of the envelope.
pub type CauseLine = Box<dyn Fn(&str, i32) -> String>;

/// A token of the platform kind that the host refuses with a recorded cause, and the line of the record that states the cause.
pub struct TokenCause {
    pub token: serde_json::Value,
    pub line: CauseLine,
}
