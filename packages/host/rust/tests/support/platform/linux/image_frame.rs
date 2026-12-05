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
pub fn transfer_image() -> Option<TransferImage> {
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
    Some(TransferImage::from(image))
}

/// The token identifier that the decision presents for a frame of the image: the number of its descriptor.
pub fn token_id(image: Option<&TransferImage>) -> u32 {
    image
        .expect("a memfd frame has a transfer image")
        .token_id()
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
