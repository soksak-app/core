//! The diagnostic input reference is implemented by input_reference.c of packages/native and called through
//! host_api_input_reference.h; the library answers each request through the diagnostic callback input_reference_reply with the
//! context that the request took (callback_handlers.rs).

use std::ffi::{CStr, CString, c_char};

use serde_json::Value;

use super::super::Handle;

/// The completion of one request, which the library answers once on the main thread.
pub type Completion = Box<dyn Fn(Result<Value, String>)>;

unsafe extern "C" {
    fn inputReference(
        window: usize,
        action: *const c_char,
        document: *const c_char,
        context: usize,
    );
    fn endInputReferenceWait(window: usize, reason: *const c_char);
}

/// The callback input_reference_reply: gives the reply or the failure to the completion of the request of context.
pub extern "C" fn replied(context: usize, value: *mut c_char, failure: *mut c_char) {
    // SAFETY: context is the completion that call boxed, which the library answers once.
    let done = unsafe { Box::from_raw(context as *mut Completion) };
    if !failure.is_null() {
        // SAFETY: the library passes a NUL-terminated text that stays valid during the callback.
        done(Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()));
        return;
    }
    let result = if value.is_null() {
        Err("input reference returned no JSON".to_owned())
    } else {
        // SAFETY: as above.
        serde_json::from_slice(unsafe { CStr::from_ptr(value) }.to_bytes())
            .map_err(|error| format!("input reference returned invalid JSON: {error}"))
    };
    done(result);
}

/// Opens, reads, focuses, waits for or closes the input reference of window and answers done once. Call it on the main thread.
pub fn call(window: Handle, action: &str, document: Option<&str>, done: Completion) {
    let values = CString::new(action).and_then(|action| {
        document
            .map(CString::new)
            .transpose()
            .map(|document| (action, document))
    });
    let (action, document) = match values {
        Ok(values) => values,
        Err(_) => {
            done(Err(
                "input reference action and document cannot contain NUL".into(),
            ));
            return;
        }
    };
    // SAFETY: the library copies nothing it keeps after the call returns, and answers the context once through
    // input_reference_reply.
    unsafe {
        inputReference(
            window,
            action.as_ptr(),
            document
                .as_ref()
                .map_or(std::ptr::null(), |value| value.as_ptr()),
            Box::into_raw(Box::new(done)) as usize,
        )
    };
}

/// The text of reason that the library receives: a reason holds no NUL, and one that does is named up to its first NUL.
pub fn reason_text(reason: &str) -> CString {
    // default: the text up to the first NUL holds no NUL, which CString takes without an error.
    CString::new(reason.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// Ends the pending wait of the reference of window, naming reason in its failure. Call it on the main thread.
pub fn end(window: Handle, reason: &str) {
    let reason = reason_text(reason);
    // SAFETY: the library reads the reason during the call.
    unsafe { endInputReferenceWait(window, reason.as_ptr()) };
}
