// The transfer images of macOS as the tests read them: the global IOSurface that the token of a frame names, looked up by its id
// as the host does, with its nonce and its pixels; a test holds its use count as the window server does while it presents it.
use std::ffi::{CString, c_char, c_void};
use std::os::fd::OwnedFd;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::{Service, answer, host, page};

type CFTypeRef = *const c_void;
type IOSurfaceRef = *mut c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(
        allocator: CFTypeRef,
        text: *const c_char,
        encoding: u32,
    ) -> CFTypeRef;
    fn CFDataGetLength(data: CFTypeRef) -> isize;
    fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
    fn CFRelease(value: CFTypeRef);
}

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    fn IOSurfaceLookup(id: u32) -> IOSurfaceRef;
    fn IOSurfaceIncrementUseCount(surface: IOSurfaceRef);
    fn IOSurfaceDecrementUseCount(surface: IOSurfaceRef);
    fn IOSurfaceLock(surface: IOSurfaceRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(surface: IOSurfaceRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(surface: IOSurfaceRef) -> *mut c_void;
    fn IOSurfaceGetBytesPerRow(surface: IOSurfaceRef) -> usize;
    fn IOSurfaceGetWidth(surface: IOSurfaceRef) -> usize;
    fn IOSurfaceGetHeight(surface: IOSurfaceRef) -> usize;
    fn IOSurfaceCopyValue(surface: IOSurfaceRef, key: CFTypeRef) -> CFTypeRef;
}

const UTF8: u32 = 0x0800_0100;
const LOCK_READ_ONLY: u32 = 1;

/// The global IOSurface that the token of a frame names.
pub struct Image {
    surface: IOSurfaceRef,
    id: u32,
}

impl Image {
    /// The image of the frame `frame`, the member `image` of an envelope; no descriptor comes with its line.
    pub fn of(frame: &Value, descriptor: Option<OwnedFd>) -> Image {
        assert!(
            descriptor.is_none(),
            "a frame of an IOSurface token comes with no descriptor: {frame}"
        );
        let id = frame["token"]["id"]
            .as_u64()
            .unwrap_or_else(|| panic!("the frame names no IOSurface id: {frame}"))
            as u32;
        // SAFETY: the call takes an id and returns a retained surface or null.
        let surface = unsafe { IOSurfaceLookup(id) };
        assert!(
            !surface.is_null(),
            "the global IOSurface {id} does not exist"
        );
        let image = Image { surface, id };
        assert_eq!(image.nonce().len(), 16);
        image
    }

    /// The identity of the image: its global id.
    pub fn id(&self) -> u64 {
        u64::from(self.id)
    }

    /// The token that a frame of the image carries: its id and its nonce.
    pub fn token(&self) -> Value {
        json!({"kind": "iosurface-global", "id": self.id, "nonce": STANDARD.encode(self.nonce())})
    }

    pub fn size(&self) -> (u32, u32) {
        // SAFETY: the surface is alive while self is.
        unsafe {
            (
                IOSurfaceGetWidth(self.surface) as u32,
                IOSurfaceGetHeight(self.surface) as u32,
            )
        }
    }

    /// The 16-byte nonce that the service stores under the key soksak.frame.
    fn nonce(&self) -> Vec<u8> {
        let key = CString::new("soksak.frame").unwrap();
        // SAFETY: the key is a NUL-terminated UTF-8 string; the data that the copy returns is released after its bytes are read.
        unsafe {
            let key = CFStringCreateWithCString(std::ptr::null(), key.as_ptr(), UTF8);
            let data = IOSurfaceCopyValue(self.surface, key);
            CFRelease(key);
            assert!(!data.is_null(), "the surface holds no soksak.frame value");
            let bytes =
                std::slice::from_raw_parts(CFDataGetBytePtr(data), CFDataGetLength(data) as usize)
                    .to_vec();
            CFRelease(data);
            bytes
        }
    }

    /// The color (red, green, blue) of the pixel at x, y; the pixels are opaque BGRA.
    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        // SAFETY: the surface is locked read-only while its base address is read within its width and height.
        unsafe {
            assert_eq!(
                IOSurfaceLock(self.surface, LOCK_READ_ONLY, std::ptr::null_mut()),
                0,
                "IOSurfaceLock"
            );
            let stride = IOSurfaceGetBytesPerRow(self.surface);
            let base = IOSurfaceGetBaseAddress(self.surface).cast::<u8>();
            let at = y as usize * stride + x as usize * 4;
            assert!(
                x < IOSurfaceGetWidth(self.surface) as u32
                    && y < IOSurfaceGetHeight(self.surface) as u32,
                "the pixel {x},{y} is outside"
            );
            let bgra = std::slice::from_raw_parts(base.add(at), 4).to_vec();
            assert_eq!(
                IOSurfaceUnlock(self.surface, LOCK_READ_ONLY, std::ptr::null_mut()),
                0,
                "IOSurfaceUnlock"
            );
            assert_eq!(bgra[3], 255, "the pixel {x},{y} is not opaque");
            (bgra[2], bgra[1], bgra[0])
        }
    }

    /// Raises the use count of the surface, as the window server does while it presents the image; the use ends when the
    /// returned value drops.
    fn hold(self) -> Hold {
        // SAFETY: the surface is alive while self is.
        unsafe { IOSurfaceIncrementUseCount(self.surface) };
        Hold(self)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: the lookup returned one retained reference, released once here.
        unsafe { CFRelease(self.surface.cast_const()) };
    }
}

struct Hold(Image);

impl Drop for Hold {
    fn drop(&mut self) {
        // SAFETY: the Hold keeps its reference to the surface, so it is alive.
        unsafe { IOSurfaceDecrementUseCount((self.0).surface) };
    }
}

/// The window server marks an IOSurface that a layer presents as in use, also after the host released it, and the service writes
/// no frame into such an image until the mark ends.
#[test]
fn an_image_in_use_by_the_window_server_is_not_written() {
    let service = Service::start();
    let mut client = service.client();
    client.send(host("tab-1", crate::drawing(1, true)));
    client.send(host("tab-1", crate::configure(1, 1)));
    let opened = client.send(page(
        "tab-1",
        json!({"operation": "open", "image": "raster"}),
    ));
    let first = client.image(&opened[1]);
    client.send(page("tab-1", json!({"operation": "rows", "count": 1})));
    let next = client.send(host("tab-1", answer("leased", 1)));
    let second = client.image(&next[0]).id();
    client.send(host("tab-1", answer("released", 1)));
    client.send(host("tab-1", answer("leased", 2)));
    let first_id = first.id();
    let in_use = first.hold();
    let third = client.send(page("tab-1", json!({"operation": "rows", "count": 0})));
    let third = client.image(&third[1]).id();
    assert!(
        third != first_id && third != second,
        "an image in use by the window server is not written: {first_id} {second} {third}"
    );
    client.send(host("tab-1", answer("consumed", 3)));
    drop(in_use);
    let fourth = client.send(page(
        "tab-1",
        json!({"operation": "color", "color": "#ffffff"}),
    ));
    assert_eq!(
        client.image(&fourth[1]).id(),
        first_id,
        "a released image that left use is written again"
    );
}
