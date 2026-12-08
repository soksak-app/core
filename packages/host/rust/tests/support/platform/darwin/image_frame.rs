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

/// The body of an envelope as a supplier sends it: an IOSurface token names its surface, so the body comes as it is, with no
/// transfer image and no supplier process.
pub fn supply(body: &str) -> super::SuppliedFrame {
    super::SuppliedFrame {
        body: body.to_string(),
        image: None,
        supplier: None,
        held: None,
    }
}

/// Checks the image that the decision presents for a frame: the global identifier of the token, without a transfer image.
pub fn check_presented(_sent: Option<u32>, id: u32, presented: Option<&TransferImage>) {
    assert!(
        id == TOKEN_ID && presented.is_none(),
        "expected id {TOKEN_ID} without a transfer image, got {id} with {}",
        presented.map_or("none".to_string(), |image| image.token_id().to_string())
    );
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
