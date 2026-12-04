// The transfer images of Linux as the tests read them: the memfd that comes with the line of a frame as SCM_RIGHTS data, checked as
// the host checks it (docs/spec/native-surfaces.md#image-frames-on-linux): its seals and its size of `width × 4 × height` bytes.
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::{FileExt, MetadataExt};

use serde_json::{Value, json};

/// The memfd of a frame.
pub struct Image {
    file: File,
    width: u32,
    height: u32,
}

impl Image {
    /// The image of the frame `frame`, the member `image` of an envelope, from the descriptor that came with its line.
    pub fn of(frame: &Value, descriptor: Option<OwnedFd>) -> Image {
        let descriptor = descriptor
            .unwrap_or_else(|| panic!("a frame of a memfd token comes with a descriptor: {frame}"));
        let file = File::from(descriptor);
        // SAFETY: the descriptor is open.
        let seals = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GET_SEALS) };
        assert!(
            seals >= 0,
            "F_GET_SEALS: {}",
            std::io::Error::last_os_error()
        );
        let required = libc::F_SEAL_SHRINK | libc::F_SEAL_GROW;
        assert_eq!(
            seals & required,
            required,
            "the memfd is sealed against shrinking and growing"
        );
        let width = frame["width"].as_u64().unwrap() as u32;
        let height = frame["height"].as_u64().unwrap() as u32;
        assert_eq!(
            file.metadata().unwrap().len(),
            u64::from(width) * 4 * u64::from(height),
            "the memfd holds the rows of the frame without padding"
        );
        Image {
            file,
            width,
            height,
        }
    }

    /// The identity of the image: the inode of its memfd.
    pub fn id(&self) -> u64 {
        self.file.metadata().unwrap().ino()
    }

    /// The token that a frame of the image carries, which names no image.
    pub fn token(&self) -> Value {
        json!({"kind": "memfd"})
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The color (red, green, blue) of the pixel at x, y; the pixels are opaque BGRA in rows of `width × 4` bytes.
    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        assert!(
            x < self.width && y < self.height,
            "the pixel {x},{y} is outside"
        );
        let mut bgra = [0u8; 4];
        self.file
            .read_exact_at(
                &mut bgra,
                (u64::from(y) * u64::from(self.width) + u64::from(x)) * 4,
            )
            .unwrap();
        assert_eq!(bgra[3], 255, "the pixel {x},{y} is not opaque");
        (bgra[2], bgra[1], bgra[0])
    }
}
