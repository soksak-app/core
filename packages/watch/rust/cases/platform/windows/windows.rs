//! The Windows implementation of the platform interface of the runner of the file watch cases.

#[path = "descriptors.rs"]
mod descriptors;

pub use descriptors::{Saved, descriptor_count, limit_descriptors, restore_descriptors};
