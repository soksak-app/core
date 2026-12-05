//! Counts the elements and documents of a web view. The implementation is sp_webview_count_objects of packages/native, which
//! evaluates the count in the page content world or in the content world of document regions, through host_api_page_objects.h;
//! it answers through the diagnostic callback page_objects_counted. It is included only in diagnostic builds.

use std::ffi::{CStr, c_char, c_long, c_void};

use super::super::Handle;
use crate::object_counts::PageObjects;

unsafe extern "C" {
    fn countPageObjects(view: *mut c_void, document: bool, handle: usize);
}

type Done = crate::object_counts::PageCountDone;

/// The callback page_objects_counted: gives the counts or the failure to the done of handle.
pub extern "C" fn counted(
    handle: usize,
    elements: c_long,
    documents: c_long,
    failure: *mut c_char,
) {
    // SAFETY: handle is the value that Box::into_raw made from done in count, and the library answers each handle once.
    let done = unsafe { Box::from_raw(handle as *mut Done) };
    let result = if failure.is_null() {
        Ok(PageObjects {
            elements: elements as usize,
            documents: documents as usize,
        })
    } else {
        // SAFETY: failure is a NUL-terminated text that the library holds during the call.
        Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned())
    };
    done(result);
}

/// Gives done the element and document counts of the web view view. Call it on the main thread.
pub fn count(view: Handle, document: bool, done: Done) {
    let handle = Box::into_raw(Box::new(done)) as usize;
    // SAFETY: the library keeps the handle as a number and answers it once through page_objects_counted.
    unsafe { countPageObjects(view as *mut c_void, document, handle) }
}
