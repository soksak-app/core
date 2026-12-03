//! The record of the native ring on Linux, which has no native ring.

use std::ffi::CStr;

/// Fails the test: the native ring is not implemented on Linux.
pub fn record(_name: &CStr) -> bool {
    panic!("record is not implemented on linux")
}

/// Fails the test: the native ring is not implemented on Linux.
pub fn record_with_fields(_class: u8, _level: u8, _name: &str, _fields: &str) -> bool {
    panic!("record_with_fields is not implemented on linux")
}

/// Fails the test: the native ring is not implemented on Linux.
pub fn wake_is_ready() -> bool {
    panic!("wake_is_ready is not implemented on linux")
}
