//! The image frames of the envelope tests on Linux: a memfd token, which names its image through the transfer image that comes
//! with its line (docs/spec/native-surfaces.md#image-frames-on-linux).

use soksak_host::platform::TransferImage;
use std::os::fd::{FromRawFd, OwnedFd};

/// The token of a frame of the platform: a memfd token, which names neither an identifier nor a nonce.
pub fn token() -> serde_json::Value {
    serde_json::json!({ "kind": "memfd" })
}

/// The nonce that the decision presents for a frame of the token: a memfd token has none, so it is zero.
pub fn nonce() -> [u8; 16] {
    [0; 16]
}

/// A transfer image as a supplier sends it: a memfd sealed against shrinking and growing. It panics when the system refuses the
/// memfd or its seals.
fn transfer_image() -> TransferImage {
    let descriptor = unsafe {
        libc::memfd_create(
            c"soksak-image-envelope-test".as_ptr(),
            libc::MFD_ALLOW_SEALING | libc::MFD_CLOEXEC,
        )
    };
    if descriptor < 0 {
        panic!("memfd_create: {}", std::io::Error::last_os_error());
    }
    let image = unsafe { OwnedFd::from_raw_fd(descriptor) };
    if unsafe {
        libc::fcntl(
            descriptor,
            libc::F_ADD_SEALS,
            libc::F_SEAL_SHRINK | libc::F_SEAL_GROW,
        )
    } < 0
    {
        panic!("F_ADD_SEALS: {}", std::io::Error::last_os_error());
    }
    TransferImage::from(image)
}

/// The body of an envelope as a supplier sends it, with the transfer image that comes with its line: a memfd sealed against
/// shrinking and growing. A memfd token names no supplier process.
pub fn supply(body: &str) -> super::SuppliedFrame {
    super::SuppliedFrame {
        body: body.to_string(),
        image: Some(transfer_image()),
        supplier: None,
        held: None,
    }
}

/// Checks the image that the decision presents for a frame: the transfer image sent, by the number of its descriptor.
pub fn check_presented(sent: Option<u32>, id: u32, presented: Option<&TransferImage>) {
    let sent = sent.expect("a memfd frame has a transfer image");
    assert_eq!(
        id, sent,
        "the decision presents the identifier of another image"
    );
    assert_eq!(
        presented.map(|image| image.token_id()),
        Some(sent),
        "the presentation holds the transfer image of its line"
    );
}

/// The tokens of the platform kind that the host refuses with a recorded cause: a memfd token that names a nonce is malformed,
/// and the record states the envelope.
pub fn token_causes() -> Vec<super::TokenCause> {
    vec![super::TokenCause {
        token: serde_json::json!({ "kind": "memfd", "nonce": "AAAA" }),
        line: Box::new(|_, _| {
            "surface=tab-1 sender=sidecar-a malformed image envelope: ".to_string()
        }),
    }]
}
