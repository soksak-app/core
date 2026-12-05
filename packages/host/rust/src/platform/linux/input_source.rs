//! The keyboard input source calls of packages/native, which selects the engines of IBus and holds the engine of each role
//! (input_source.c), called through host_api_input_source.h; the library answers a selection through the diagnostic callback
//! native_input_source_adopted with the key that the selection took (callback_handlers.rs). They are included only in diagnostic
//! builds.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};

use super::super::InputSourceEnd;

unsafe extern "C" {
    fn main_sp_input_source_current() -> *mut c_char;
    fn inputSourceRoleIdentifier(role: *const c_char) -> *const c_char;
    fn inputSourceIdentifierRole(identifier: *const c_char) -> *const c_char;
    fn inputSourceSelectAndAwait(identifier: *const c_char, callback: usize);
    fn endInputSourceSelection(callback: usize, reason: *const c_char);
    fn free(pointer: *mut c_void);
}

/// The adoption of a selection, which the library calls once on the main thread.
type Adopted = Box<dyn Fn(Result<(), String>)>;

thread_local! {
    /// The adoptions of the selections that wait, by their key. The library and the callbacks run on the main thread.
    static PENDING: RefCell<HashMap<usize, Adopted>> = RefCell::new(HashMap::new());
    /// The key of the next selection, a number that is never used again, so an end after the adoption cannot end a later
    /// selection.
    static NEXT_KEY: Cell<usize> = const { Cell::new(1) };
}

/// Returns the role of the global engine of IBus, None for an engine without a role, and its engine name. Call it on the main
/// thread.
pub fn current() -> Result<(Option<String>, String), String> {
    // SAFETY: the library returns a malloc-allocated NUL-terminated text or NULL.
    let pointer = unsafe { main_sp_input_source_current() };
    if pointer.is_null() {
        return Err(
            "the selected keyboard input source could not be read: the application log names the reason"
                .into(),
        );
    }
    // SAFETY: as above.
    let identifier = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the role is a static string of the role table of packages/native, or null.
    let role = unsafe { inputSourceIdentifierRole(pointer) };
    let role = (!role.is_null()).then(|| {
        // SAFETY: as above.
        unsafe { CStr::from_ptr(role) }
            .to_string_lossy()
            .into_owned()
    });
    // SAFETY: the text was allocated by the library with malloc.
    unsafe { free(pointer as *mut c_void) };
    Ok((role, identifier))
}

/// Selects the engine of role and calls adopted after IBus reported it. Call it on the main thread.
pub fn select(role: &str, adopted: Adopted) -> InputSourceEnd {
    let Ok(wanted) = CString::new(role) else {
        adopted(Err("input source role contains NUL".into()));
        return Box::new(|_| {});
    };
    // SAFETY: the role table returns a static string or null.
    let identifier = unsafe { inputSourceRoleIdentifier(wanted.as_ptr()) };
    if identifier.is_null() {
        adopted(Err(format!(
            "the input source role {role:?} has no input source on linux"
        )));
        return Box::new(|_| {});
    }
    await_selection(identifier, adopted)
}

/// Selects the engine with identifier source and calls adopted after IBus reported it. Call it on the main thread.
pub fn restore(source: &str, adopted: Adopted) -> InputSourceEnd {
    let Ok(wanted) = CString::new(source) else {
        adopted(Err("input source identifier contains NUL".into()));
        return Box::new(|_| {});
    };
    await_selection(wanted.as_ptr(), adopted)
}

fn await_selection(identifier: *const c_char, adopted: Adopted) -> InputSourceEnd {
    let key = NEXT_KEY.with(|next| {
        let key = next.get();
        next.set(key + 1);
        key
    });
    // The adoption is registered before the call, because the library adopts a selected engine before the call returns.
    PENDING.with(|pending| pending.borrow_mut().insert(key, adopted));
    // SAFETY: the library reads the identifier during the call and answers the key once through native_input_source_adopted.
    unsafe { inputSourceSelectAndAwait(identifier, key) };
    Box::new(move |reason| {
        let reason = reason_text(reason);
        // SAFETY: the library reads the reason during the call; a key without a pending selection ends nothing.
        unsafe { endInputSourceSelection(key, reason.as_ptr()) };
    })
}

/// The text of reason that the library receives: a reason holds no NUL, and one that does is named up to its first NUL.
pub fn reason_text(reason: &str) -> CString {
    // default: the text up to the first NUL holds no NUL, which CString takes without an error.
    CString::new(reason.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// The callback native_input_source_adopted: gives the end of the selection of key to its adoption.
pub extern "C" fn adopted(key: usize, failure: *mut c_char) {
    let Some(adopted) = PENDING.with(|pending| pending.borrow_mut().remove(&key)) else {
        eprintln!(
            "native callback native_input_source_adopted arrived for the key {key}, which no selection waits for"
        );
        std::process::abort();
    };
    if failure.is_null() {
        adopted(Ok(()));
    } else {
        // SAFETY: the library passes a NUL-terminated text that stays valid during the callback.
        adopted(Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()));
    }
}
