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

/// An image envelope as a supplier sends it: the body, the transfer image that comes with its line and the process that supplies
/// its image, each where the token of the platform needs it, and what the frame holds open while it lives, such as the section
/// that a section token names.
pub struct SuppliedFrame {
    pub body: String,
    pub image: Option<soksak_host::platform::TransferImage>,
    pub supplier: Option<std::sync::Arc<soksak_host::platform::ImageSupplier>>,
    pub held: Option<Box<dyn std::any::Any>>,
}

impl SuppliedFrame {
    /// The identifier of the transfer image that comes with the line, before the message takes it.
    pub fn sent(&self) -> Option<u32> {
        self.image.as_ref().map(|image| image.token_id())
    }

    /// The message body as the readers of the transports give it: the body with the transfer image and the supplier.
    pub fn message(&mut self) -> soksak_host::message_body::MessageBody<'_> {
        let message = soksak_host::message_body::MessageBody::read(&self.body);
        if let Some(image) = self.image.take() {
            message.give_transfer_image(image);
        }
        if let Some(supplier) = &self.supplier {
            message.give_image_supplier(supplier.clone());
        }
        message
    }
}
