//! The one resolver of spec surfaces ([grammar](../../../docs/spec/plugin-ui.md#trees-slots-and-seats),
//! [rules](../../../notes/resolve-rules.md), F2190): a spec, the messages of its service and the local input give the drawn tree, the
//! events and the problems. It is pure: it holds no clock, no promise and no name of a host. A native host links it, and the page and
//! mygo run the same crate built for wasm32 through [`wasm`], with the same bytes as the answer.

mod build;
pub mod protocol;
mod spec;
mod surface;
pub mod text;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use spec::Kind;
pub use surface::{Mount, Surface};
