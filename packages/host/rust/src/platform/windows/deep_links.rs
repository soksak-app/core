//! The deep links of Windows. Windows opens an address of a URL scheme by starting the program that the key
//! `HKEY_CURRENT_USER\Software\Classes\<scheme>` of the user names, with the address as an argument (Registering an Application
//! to a URI Scheme), so the host registers its program there at each start and reads the address of its start from the
//! application arguments (docs/spec/hosts.md#application-arguments). Each such start is a new process: a process that finds a
//! running process of the same application identifier delivers its address to that process and ends, and a start without an
//! address runs without deep links.
//!
//! The running process owns a message-only window whose class name holds the application identifier, and a later process sends
//! it the address in a `WM_COPYDATA` message, as the Go host does with the same class name and tag. Windows gives no notice for
//! an address that a running program should receive, so the window is the channel between the two processes. The host does this
//! before it opens the configuration directory, because the running process holds its lock.

use std::cell::OnceCell;

use ::windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, SetLastError, WIN32_ERROR,
    WPARAM,
};
use ::windows::Win32::System::DataExchange::COPYDATASTRUCT;
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowExW, HWND_MESSAGE, RegisterClassW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPYDATA, WNDCLASSW,
};
use ::windows::core::{HSTRING, PCWSTR};

use super::super::DeepLinkStart;

/// The tag of a `WM_COPYDATA` message that carries a deep link, `SOKL` in ASCII.
const LINK_TAG: usize = 0x534f_4b4c;

/// The time that a later process waits for the running process to take its address.
const SEND_WAIT_MS: u32 = 5000;

thread_local! {
    /// The receiver of the deep links of the window of this process, which runs on the thread of the window.
    static OPENED: OnceCell<Box<dyn Fn(String)>> = const { OnceCell::new() };
}

/// The class name of the window that receives the deep links of the application identifier id.
pub(super) fn class_name(id: &str) -> HSTRING {
    HSTRING::from(format!("soksak-deep-links-{id}"))
}

/// Writes one string value of a key of the current user.
fn set_string(key: HKEY, name: Option<&str>, value: &str) -> Result<(), String> {
    let bytes: Vec<u8> = value
        .encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let name = name.map(HSTRING::from);
    let name = name
        .as_ref()
        .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
    // SAFETY: the key is open for writing, and the name and the bytes live during the call.
    unsafe { RegSetValueExW(key, name, None, REG_SZ, Some(&bytes)) }
        // silent: ok turns the status of RegSetValueExW into the Result reported on the next line
        .ok()
        .map_err(|error| format!("registry value: {error}"))
}

/// Creates or opens the key path of the current user, writes its values and closes it.
fn write_key(path: &str, values: &[(Option<&str>, &str)]) -> Result<(), String> {
    let mut key = HKEY::default();
    // SAFETY: the path lives during the call and key is valid for one write.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    }
    // silent: ok turns the status of RegCreateKeyExW into the Result reported on the next line
    .ok()
    .map_err(|error| format!("registry key {path}: {error}"))?;
    let written = values
        .iter()
        .try_for_each(|(name, value)| set_string(key, *name, value));
    // SAFETY: the key was opened above and is closed once.
    let closed = unsafe { RegCloseKey(key) }
        // silent: ok turns the status of RegCloseKey into the Result reported on the next line
        .ok()
        .map_err(|error| format!("registry key {path}: close: {error}"));
    written.and(closed)
}

/// Registers the running program as the program of the URL scheme scheme for the current user, with the command
/// `"<program>" "%1"`.
pub(super) fn register_scheme(scheme: &str) -> Result<(), String> {
    let program =
        std::env::current_exe().map_err(|error| format!("the program path is unknown: {error}"))?;
    let root = format!("Software\\Classes\\{scheme}");
    write_key(
        &root,
        &[(None, &format!("URL:{scheme}")), (Some("URL Protocol"), "")],
    )?;
    write_key(
        &format!("{root}\\shell\\open\\command"),
        &[(None, &format!("\"{}\" \"%1\"", program.display()))],
    )
}

/// The procedure of the deep link window: a `WM_COPYDATA` message with the link tag carries one address in UTF-16.
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA {
        // SAFETY: the system passes a COPYDATASTRUCT with WM_COPYDATA, valid for the time of the message.
        let data = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if data.dwData == LINK_TAG {
            let units = if data.cbData == 0 {
                &[][..]
            } else {
                // SAFETY: the sender wrote cbData bytes of UTF-16 at lpData.
                unsafe {
                    std::slice::from_raw_parts(data.lpData as *const u16, data.cbData as usize / 2)
                }
            };
            match address_of(units) {
                Ok(address) => OPENED.with(|opened| {
                    if let Some(opened) = opened.get() {
                        opened(address);
                    }
                }),
                Err(failure) => super::application_log::log_error("deep link", failure),
            }
            return LRESULT(1);
        }
    }
    // SAFETY: the procedure passes the other messages of its window on.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The deep link window of a running process of the application identifier id, or None when no process owns one. FindWindowExW
/// answers no window both when none matches, which leaves the error of the thread at the zero that is set before the call, and
/// when the search fails, whose error is reported.
pub(super) fn running_window(id: &str) -> Result<Option<HWND>, String> {
    let class = class_name(id);
    // SAFETY: SetLastError only writes the error of this thread.
    unsafe { SetLastError(WIN32_ERROR(0)) };
    // SAFETY: the class name lives during the call; a message-only window is found under HWND_MESSAGE.
    match unsafe { FindWindowExW(Some(HWND_MESSAGE), None, &class, PCWSTR::null()) } {
        Ok(window) => Ok(Some(window)),
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(format!(
            "the deep link window of {id} cannot be found: {error}"
        )),
    }
}

/// The address that another process sent as UTF-16 units, or the reason that the units are no UTF-16 text: a code unit without its
/// pair names no character, so the address is refused rather than delivered with a replaced character.
fn address_of(units: &[u16]) -> Result<String, String> {
    let mut at = 0;
    while at < units.len() {
        let unit = units[at];
        let paired = (0xD800..0xDC00).contains(&unit)
            && units
                .get(at + 1)
                .is_some_and(|next| (0xDC00..0xE000).contains(next));
        if paired {
            at += 2;
            continue;
        }
        if (0xD800..0xE000).contains(&unit) {
            return Err(format!(
                "an address of another process is no UTF-16 text: the code unit {unit:#06x} at {at} has no pair"
            ));
        }
        at += 1;
    }
    // Every code unit above has its pair, so the conversion replaces no character.
    Ok(String::from_utf16_lossy(units))
}

/// Sends address to the deep link window of the running process.
pub(super) fn send(window: HWND, address: &str) -> Result<(), String> {
    let units: Vec<u16> = address.encode_utf16().collect();
    let data = COPYDATASTRUCT {
        dwData: LINK_TAG,
        cbData: u32::try_from(units.len() * 2)
            .map_err(|_| format!("the address of {} characters is too long", units.len()))?,
        lpData: units.as_ptr() as *mut _,
    };
    let mut answer = 0usize;
    // SAFETY: data and the units live during the call, which waits for the receiver.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_ABORTIFHUNG,
            SEND_WAIT_MS,
            Some(&mut answer),
        )
    };
    if sent.0 == 0 || answer != 1 {
        // SAFETY: GetLastError reads the error of the call above on this thread.
        let error = unsafe { GetLastError() };
        return Err(format!(
            "the running process did not take the deep link within {SEND_WAIT_MS} ms: {error:?}"
        ));
    }
    Ok(())
}

/// Creates the deep link window of the application identifier id on this thread, whose messages opened receives.
fn listen(id: &str, opened: Box<dyn Fn(String)>) -> Result<(), String> {
    let class = class_name(id);
    // SAFETY: GetModuleHandleW of no name reads the module of the program.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map_err(|error| format!("the program module is unknown: {error}"))?;
    let description = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance.into(),
        lpszClassName: PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    // SAFETY: the description and its class name live during the call.
    if unsafe { RegisterClassW(&description) } == 0 {
        // SAFETY: GetLastError reads the error of the call above on this thread.
        let error = unsafe { GetLastError() };
        if error != ERROR_CLASS_ALREADY_EXISTS {
            return Err(format!(
                "the deep link window class is not registered: {error:?}"
            ));
        }
    }
    OPENED
        .with(|held| held.set(opened))
        .map_err(|_| "the deep links are received twice".to_string())?;
    // SAFETY: the class is registered above, and a message-only window has no parent other than HWND_MESSAGE.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            &class,
            &class,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|error| format!("the deep link window is not created: {error}"))?;
    Ok(())
}

/// Registers the program for scheme and makes this process receive through opened the deep links of the application identifier
/// id that later starts deliver. When another process of the identifier receives them, a start with an address sends it there
/// and answers `Delivered`, so the caller ends the start, and a start without an address answers `Elsewhere`. Call it on the UI
/// thread, whose message loop dispatches the messages of the window.
pub fn receive(
    id: &str,
    scheme: &str,
    address: Option<&str>,
    opened: Box<dyn Fn(String)>,
) -> Result<DeepLinkStart, String> {
    register_scheme(scheme).map_err(|error| format!("deep link scheme: {error}"))?;
    match (running_window(id)?, address) {
        (Some(window), Some(address)) => {
            send(window, address)?;
            Ok(DeepLinkStart::Delivered)
        }
        (Some(_), None) => Ok(DeepLinkStart::Elsewhere),
        (None, _) => {
            listen(id, opened)?;
            Ok(DeepLinkStart::Received)
        }
    }
}

#[cfg(test)]
#[path = "deep_links_test.rs"]
mod tests;
