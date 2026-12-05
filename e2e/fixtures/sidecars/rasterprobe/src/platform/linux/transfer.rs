// The transfer images of the fixture on Linux: memfds of exactly `width × 4 × height` bytes of BGRA rows without padding, sealed
// against shrinking and growing before they are sent (docs/spec/native-surfaces.md#image-frames-on-linux). The token names no
// image: the descriptor travels as SCM_RIGHTS data with the line of each frame, and the host reads the file only while it holds
// it, so a memfd needs no in-use mark and the service writes only into one that is neither in flight nor leased.
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::MetadataExt;

use serde_json::{Value, json};

use crate::raster::{Scene, paint};

/// One sealed memfd that the service owns and keeps mapped until it drops it.
pub struct Surface {
    file: File,
    pixels: *mut u8,
    length: usize,
    id: u64,
    width: u32,
    height: u32,
}

// SAFETY: the mapping belongs to the surface alone, and the service uses each surface under its one lock.
unsafe impl Send for Surface {}

impl Surface {
    pub fn create(width: u32, height: u32) -> Result<Surface, String> {
        if width == 0 || height == 0 {
            return Err(format!("an image of {width}x{height} has no pixels"));
        }
        let length = (width as usize)
            .checked_mul(4)
            .and_then(|row| row.checked_mul(height as usize))
            .ok_or_else(|| format!("an image of {width}x{height} exceeds the address space"))?;
        // SAFETY: the name is NUL-terminated.
        let descriptor = unsafe {
            libc::memfd_create(
                c"soksak-rasterprobe-frame".as_ptr(),
                libc::MFD_ALLOW_SEALING | libc::MFD_CLOEXEC,
            )
        };
        if descriptor < 0 {
            return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
        }
        // SAFETY: memfd_create returned a new descriptor that nothing else owns.
        let file = File::from(unsafe { OwnedFd::from_raw_fd(descriptor) });
        file.set_len(length as u64)
            .map_err(|error| format!("ftruncate {length}: {error}"))?;
        // SAFETY: the descriptor is open.
        if unsafe {
            libc::fcntl(
                file.as_raw_fd(),
                libc::F_ADD_SEALS,
                libc::F_SEAL_SHRINK | libc::F_SEAL_GROW,
            )
        } < 0
        {
            return Err(format!("F_ADD_SEALS: {}", std::io::Error::last_os_error()));
        }
        let id = file
            .metadata()
            .map_err(|error| format!("fstat memfd: {error}"))?
            .ino();
        // SAFETY: the file holds `length` bytes, and the shared mapping lives until the surface drops it.
        let pixels = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if pixels == libc::MAP_FAILED {
            return Err(format!(
                "mmap {length}: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Surface {
            file,
            pixels: pixels.cast(),
            length,
            id,
            width,
            height,
        })
    }

    /// The inode of the memfd, which the frame event reports: the host tells the files of frames apart by it.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The token of the image envelope, which names no image.
    pub fn token(&self) -> Value {
        json!({"kind": "memfd"})
    }

    /// The descriptor that travels with the line of a frame.
    pub fn descriptor(&self) -> Option<RawFd> {
        Some(self.file.as_raw_fd())
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// A memfd has no in-use mark: the host reads it only while it holds it, which the answers of the frames report.
    pub fn in_use(&self) -> bool {
        false
    }

    pub fn paint(&mut self, scene: &Scene) -> Result<(), String> {
        if (scene.width, scene.height) != (self.width, self.height) {
            return Err(format!(
                "a scene of {}x{} does not fit a surface of {}x{}",
                scene.width, scene.height, self.width, self.height
            ));
        }
        // SAFETY: the mapping holds `length` bytes while the surface lives, and only this surface writes it.
        let buffer = unsafe { std::slice::from_raw_parts_mut(self.pixels, self.length) };
        paint(buffer, self.width as usize * 4, scene);
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: the mapping was created with this address and length and is unmapped once here.
        if unsafe { libc::munmap(self.pixels.cast(), self.length) } != 0 {
            crate::events::record(
                "error",
                "frame",
                &format!("munmap: {}", std::io::Error::last_os_error()),
            );
        }
    }
}
