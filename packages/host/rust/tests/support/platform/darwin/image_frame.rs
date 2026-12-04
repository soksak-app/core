//! The image frames of the envelope tests on macOS: an IOSurface token, which names the global identifier of its surface and its
//! nonce, and comes with no transfer image (docs/spec/sidecars.md#image-envelope).

use soksak_host::platform::TransferImage;

/// The global identifier that the token of the tests names.
const TOKEN_ID: u32 = 12345;

/// The token of a frame of the platform: an IOSurface token with an identifier and the nonce of the bytes 0 to 15, which differ
/// from zero, so a copy of the nonce can be told apart from a nonce that was not read.
pub fn token() -> serde_json::Value {
    serde_json::json!({ "kind": "iosurface-global", "id": TOKEN_ID, "nonce": "AAECAwQFBgcICQoLDA0ODw==" })
}

/// The nonce that the decision presents for a frame of the token: the bytes 0 to 15.
pub fn nonce() -> [u8; 16] {
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
}

/// No transfer image: an IOSurface token names its surface, so no transfer image comes with its line.
pub fn transfer_image() -> Option<TransferImage> {
    None
}

/// The token identifier that the decision presents for a frame: the global identifier of the token.
pub fn token_id(_image: Option<&TransferImage>) -> u32 {
    TOKEN_ID
}

/// The tokens of the platform kind that the host refuses with a recorded cause: a nonce that is not base64 and a nonce that does
/// not decode to 16 bytes.
pub fn token_causes() -> Vec<super::TokenCause> {
    let cause = |nonce: &str, want: &'static str| super::TokenCause {
        token: serde_json::json!({ "kind": "iosurface-global", "id": TOKEN_ID, "nonce": nonce }),
        line: Box::new(move |frame, sequence| {
            format!("surface=tab-1 name=view sender=sidecar-a {frame} sequence={sequence} {want}")
        }),
    };
    vec![
        cause("!!!", "nonce is not base64: "),
        cause("AAAA", "nonce is 3 bytes, want 16"),
    ]
}
