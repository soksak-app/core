//! The Secret Service of the session bus holds a secret setting value as one item of the service and the account
//! (docs/spec/settings.md#secret-settings). The shared native library stores the item through libsecret (secret.h), and this module
//! binds it as the Linux module binds every operation of the library (docs/spec/hosts.md#linux-state), so the Rust and the Go hosts
//! store the same item. The calls run on the calling thread and start no subprocess.

use std::ffi::{CStr, CString, c_char};

use base64::Engine;
use serde_json::Value;

unsafe extern "C" {
    fn sp_secret_set(
        service: *const c_char,
        account: *const c_char,
        value: *const u8,
        length: usize,
    ) -> *mut c_char;
    fn sp_secret_get(service: *const c_char, account: *const c_char) -> *mut c_char;
    fn sp_secret_delete(service: *const c_char, account: *const c_char) -> *mut c_char;
}

fn text(field: &str, value: &str) -> Result<CString, String> {
    CString::new(value).map_err(|_| format!("secret {field} contains a NUL byte"))
}

/// Reads the JSON result of the library: an error result is the error, and any other result is returned.
fn result(pointer: *mut c_char) -> Result<Value, String> {
    if pointer.is_null() {
        return Err("secret native call returned null".into());
    }
    // SAFETY: the library answers a NUL-terminated text that the caller frees with free.
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .map(str::to_owned);
    // SAFETY: the text was allocated by the library with malloc and is not used after this call.
    unsafe { libc::free(pointer.cast()) };
    let text = text.map_err(|e| format!("secret response is not UTF-8: {e}"))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("invalid secret response: {e}"))?;
    match value.get("status").and_then(Value::as_str) {
        Some("ok" | "absent") => Ok(value),
        Some("error") => Err(value
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("secret error without its text: {text}"))?),
        _ => Err(format!("invalid secret status: {text}")),
    }
}

/// Writes value as the item of service and account, replacing an earlier value.
pub fn set_secret(service: &str, account: &str, value: &[u8]) -> Result<(), String> {
    let (service, account) = (text("service", service)?, text("account", account)?);
    // SAFETY: the texts and the bytes live during the call, which copies them.
    result(unsafe {
        sp_secret_set(
            service.as_ptr(),
            account.as_ptr(),
            value.as_ptr(),
            value.len(),
        )
    })
    .map(|_| ())
}

/// Returns the value of the item of service and account, or None when no item exists.
pub fn get_secret(service: &str, account_name: &str) -> Result<Option<Vec<u8>>, String> {
    let (service, account) = (text("service", service)?, text("account", account_name)?);
    // SAFETY: the texts live during the call, which copies them.
    let value = result(unsafe { sp_secret_get(service.as_ptr(), account.as_ptr()) })?;
    if value.get("status").and_then(Value::as_str) == Some("absent") {
        return Ok(None);
    }
    let encoded = value
        .get("value")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("the secret of account {account_name} has no value"))?;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map(Some)
        .map_err(|e| format!("invalid secret value of account {account_name}: {e}"))
}

/// Removes the item of service and account. Removing a missing item succeeds.
pub fn delete_secret(service: &str, account: &str) -> Result<(), String> {
    let (service, account) = (text("service", service)?, text("account", account)?);
    // SAFETY: the texts live during the call, which copies them.
    result(unsafe { sp_secret_delete(service.as_ptr(), account.as_ptr()) }).map(|_| ())
}
