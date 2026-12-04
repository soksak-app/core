//! The failures of the requests of the workbench ([errors](../../../docs/spec/exposure.md#errors)).

/// FAILED is the code of a request whose handler failed.
pub const FAILED: i32 = -32000;

/// UNREGISTERED is the code of a request for a name that is declared and has no registration, such as an element name without an
/// element in the last frame.
pub const UNREGISTERED: i32 = 1002;

/// Refusal is the failure of a request with its code and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: i32,
    pub message: String,
}
