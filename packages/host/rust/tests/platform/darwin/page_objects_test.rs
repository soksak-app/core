//! The count of the objects of a page of the macOS module (src/platform/darwin/page_objects.rs) against the main web view of a real
//! window of the host test library; the library answers on the main thread.

use std::sync::mpsc;

use soksak_host_test_support::platform::surface_drawing::{self, wait_until};

// The count of a loaded page in the page content world holds its elements, and the library answers it on the main thread.
// contract: platform.darwin.page-object-count-goes-through-the-library
pub fn the_objects_of_a_page_are_counted_through_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let (native, main) = surface_drawing::create_main_window(200.0, 200.0, "main-page.html")?;
    let (sender, answers) = mpsc::channel();
    let counted = surface_drawing::release_pool(|| {
        platform.count_page_objects(
            main as usize,
            false,
            Box::new(move |result| sender.send(result).expect("the test waits")),
        )?;
        wait_until(|| answers.try_recv().ok())
    });
    let closed = surface_drawing::close_window(native);
    let counted = match counted {
        Ok(Ok(objects)) if objects.elements > 0 => Ok(()),
        other => Err(format!(
            "the count of the loaded page answered {other:?}, want its elements"
        )),
    };
    counted.and(closed).and(surface_drawing::end_native_test())
}
