//! The image frames of the envelope tests on Windows, which presents no image: each call fails its test with the name of the
//! operation.

use soksak_host::platform::TransferImage;

/// Fails the test: the image frame token is not implemented on Windows.
pub fn token() -> serde_json::Value {
    panic!("the image frame token is not implemented on windows")
}

/// Fails the test: the image frame nonce is not implemented on Windows.
pub fn nonce() -> [u8; 16] {
    panic!("the image frame nonce is not implemented on windows")
}

/// Fails the test: the image frame transfer image is not implemented on Windows.
pub fn transfer_image() -> Option<TransferImage> {
    panic!("the image frame transfer image is not implemented on windows")
}

/// Fails the test: the image frame token identifier is not implemented on Windows.
pub fn token_id(_image: Option<&TransferImage>) -> u32 {
    panic!("the image frame token identifier is not implemented on windows")
}

/// Fails the test: the image token causes are not implemented on Windows.
pub fn token_causes() -> Vec<super::TokenCause> {
    panic!("the image token causes are not implemented on windows")
}
