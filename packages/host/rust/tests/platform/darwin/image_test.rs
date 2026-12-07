//! The image regions of the macOS module (src/platform/darwin/image.rs) against the native library on a real window with its main web
//! view and a surface host.

use soksak_host::platform::{Handle, ImagePresentation, Insets};
use soksak_host_test_support::platform::surface_drawing::{
    close_window, create_main_window, release_pool,
};

unsafe extern "C" {
    fn sp_host_test_window_image_regions(window: usize, count: *mut u64)
    -> *const std::ffi::c_char;
}

/// The number of image regions under the content view of window.
fn image_regions(window: usize) -> Result<u64, String> {
    let mut count = 0;
    // SAFETY: the window is open, and count receives the number.
    let text = unsafe { sp_host_test_window_image_regions(window, &mut count) };
    if text.is_null() {
        Ok(count)
    } else {
        // SAFETY: the host test library returns a static message.
        Err(unsafe { std::ffi::CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned())
    }
}

// An image region is a view of the surface host that the library places by its insets, describes in its facts, refuses a
// presentation of a surface that does not exist with the reason of the library, and removes at its close; a name or a text with a
// NUL byte is refused before the library.
// contract: platform.darwin.image-regions-go-through-the-library
pub fn an_image_region_is_a_view_of_the_surface_host() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let (window, _main) = create_main_window(400.0, 300.0, "main-page.html")?;
    let checked = release_pool(|| -> Result<(), String> {
        let surface = platform.create_surface(window.address())?;
        // The surface host fills the window and shows, so the region takes its insets in the frame of the window.
        platform.place_surface(surface, 0.0, 0.0, 400.0, 300.0)?;
        platform.set_surface_hidden_handle(surface, false)?;
        let checked = (|| -> Result<(), String> {
            let refused = platform.create_image(surface, "vi\0ew", Box::new(|_| {}), None);
            if refused != Err("image region name contains a NUL byte".to_string()) {
                return Err(format!("a name with a NUL byte answered {refused:?}"));
            }
            let image: Handle = platform.create_image(surface, "view", Box::new(|_| {}), None)?;
            let placed = (|| -> Result<(), String> {
                if image_regions(window.address())? != 1 {
                    return Err("the created region is not a view of the window".into());
                }
                let insets = Insets {
                    left: 10.0,
                    top: 20.0,
                    right: 30.0,
                    bottom: 40.0,
                };
                platform.place_image(image, insets, true)?;
                let facts: serde_json::Value = serde_json::from_str(&platform.image_facts(image)?)
                    .map_err(|error| error.to_string())?;
                let frame = &facts["frame"];
                let want =
                    serde_json::json!({"x": 10.0, "y": 20.0, "width": 360.0, "height": 240.0});
                if *frame != want || facts["visible"] != true {
                    return Err(format!(
                        "the placed region has the facts {facts}, want the frame {want} and visible"
                    ));
                }
                let presented = platform.present_image(
                    image,
                    ImagePresentation {
                        token_id: 0,
                        nonce: [0; 16],
                        width: 4.0,
                        height: 4.0,
                        scale: 1.0,
                        generation: 1,
                        raster: 1,
                        sequence: 1,
                    },
                );
                match presented {
                    Err(reason) if !reason.is_empty() => {}
                    answer => {
                        return Err(format!(
                            "a presentation of a missing surface answered {answer:?}"
                        ));
                    }
                }
                let text = platform.text_image(image, "a\0b");
                if text != Err("image text contains a NUL byte".to_string()) {
                    return Err(format!("a text with a NUL byte answered {text:?}"));
                }
                Ok(())
            })();
            platform.close_image(image)?;
            placed?;
            if image_regions(window.address())? != 0 {
                return Err("the closed region is still a view of the window".into());
            }
            Ok(())
        })();
        platform.close_surface(surface)?;
        checked
    });
    close_window(window)?;
    checked
}
