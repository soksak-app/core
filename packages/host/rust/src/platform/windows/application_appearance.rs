//! The application appearance owner of the process (docs/spec/hosts.md#application-appearance) on Windows: the setting
//! AppsUseLightTheme of the personalization of the user, which Windows applies to the applications as their light or dark mode.
//! The watch asks the registry for a notification of each change of a value of the personalization key (RegNotifyChangeKeyValue)
//! and reads the setting again after each one.

use std::cell::RefCell;
use std::sync::mpsc;

use ::windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE, WAIT_OBJECT_0, WIN32_ERROR,
};
use ::windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_QUERY_VALUE, REG_NOTIFY_CHANGE_LAST_SET,
    RRF_RT_REG_DWORD, RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use ::windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use ::windows::core::{PCWSTR, w};

use super::ui_thread::post;
use crate::application_log::log_error;

/// The personalization key of the current user that holds AppsUseLightTheme.
const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

/// The text of a failure of the system.
fn failure(error: WIN32_ERROR) -> ::windows::core::Error {
    ::windows::core::Error::from_hresult(error.to_hresult())
}

/// Reads AppsUseLightTheme from key, an open personalization key, or from the personalization key of the current user.
pub(super) fn read_light_theme(key: Option<HKEY>) -> Result<u32, WIN32_ERROR> {
    let (key, subkey) = match key {
        Some(key) => (key, PCWSTR::null()),
        None => (HKEY_CURRENT_USER, PERSONALIZE),
    };
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: value holds the DWORD that the flag RRF_RT_REG_DWORD allows, and size names its size.
    let result = unsafe {
        RegGetValueW(
            key,
            subkey,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if result.is_ok() {
        Ok(value)
    } else {
        Err(result)
    }
}

/// The dark flag of a read of AppsUseLightTheme: 0 is the dark mode and 1 the light mode.
pub(super) fn dark_of_light_theme(read: Result<u32, WIN32_ERROR>) -> Result<bool, String> {
    match read {
        // default: a user who never chose a mode has no setting, and Windows shows the applications in the light mode then.
        Err(error) if error == ERROR_FILE_NOT_FOUND => Ok(false),
        Err(error) => Err(format!(
            r"application appearance: AppsUseLightTheme of HKCU\{PERSONALIZE_KEY}: {}",
            failure(error)
        )),
        Ok(0) => Ok(true),
        Ok(1) => Ok(false),
        Ok(value) => Err(format!(
            r"application appearance: AppsUseLightTheme of HKCU\{PERSONALIZE_KEY} holds {value}, not 0 or 1"
        )),
    }
}

/// Returns whether the applications of the user are in the dark mode.
pub fn is_dark() -> Result<bool, String> {
    dark_of_light_theme(read_light_theme(None))
}

/// The dark flag that the watch reported last and the function that receives each change.
pub(super) struct Watch {
    pub(super) dark: bool,
    pub(super) changed: crate::appearance::Changed,
}

impl Watch {
    /// Gives dark to changed when it differs from the flag reported last.
    pub(super) fn read(&mut self, dark: bool) {
        if dark == self.dark {
            return;
        }
        self.dark = dark;
        (self.changed)(dark);
    }
}

thread_local! {
    /// The one watch of the process, held on the UI thread, which starts it and receives its changes.
    pub(super) static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Starts the watch; changed runs on the UI thread with the dark flag of each change. The watch does not report the flag at its
/// start. The registration of a notification belongs to the thread that made it, so the watch runs on a thread of its own for
/// its whole life. Call it on the UI thread.
pub fn observe(changed: crate::appearance::Changed) -> Result<(), String> {
    if WATCH.with(|watch| watch.borrow().is_some()) {
        return Err("the application appearance is already watched".into());
    }
    let (started, start) = mpsc::channel();
    crate::routine::spawn_named("appearance-watch", move || watch(started));
    let dark = start.recv().map_err(|error| {
        format!("application appearance: the watch ended before its start: {error}")
    })??;
    WATCH.with(|watch| *watch.borrow_mut() = Some(Watch { dark, changed }));
    Ok(())
}

/// The key and the event of the watch, closed when the watch ends.
struct Registration {
    key: HKEY,
    event: HANDLE,
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: the key and the event belong to this value and are closed once.
        let closed = unsafe { RegCloseKey(self.key) };
        if closed.is_err() {
            log_error(
                "application appearance",
                format!("RegCloseKey: {}", failure(closed)),
            );
        }
        if !self.event.is_invalid() {
            // SAFETY: as above.
            if let Err(error) = unsafe { CloseHandle(self.event) } {
                log_error("application appearance", format!("CloseHandle: {error}"));
            }
        }
    }
}

impl Registration {
    fn notify(&self) -> Result<(), String> {
        // SAFETY: the key was opened with KEY_NOTIFY and the event lives while this value lives.
        let result = unsafe {
            RegNotifyChangeKeyValue(
                self.key,
                false,
                REG_NOTIFY_CHANGE_LAST_SET,
                Some(self.event),
                true,
            )
        };
        if result.is_ok() {
            Ok(())
        } else {
            Err(format!(
                r"application appearance: RegNotifyChangeKeyValue of HKCU\{PERSONALIZE_KEY}: {}",
                failure(result)
            ))
        }
    }
}

fn register() -> Result<Registration, String> {
    let mut key = HKEY::default();
    // SAFETY: the call writes the opened key.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            None,
            KEY_QUERY_VALUE | KEY_NOTIFY,
            &mut key,
        )
    };
    if opened.is_err() {
        return Err(format!(
            r"application appearance: HKCU\{PERSONALIZE_KEY}: {}",
            failure(opened)
        ));
    }
    let mut registration = Registration {
        key,
        event: HANDLE::default(),
    };
    // SAFETY: an unnamed auto-reset event that this registration owns.
    registration.event = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }
        .map_err(|error| format!("application appearance: CreateEvent: {error}"))?;
    registration.notify()?;
    Ok(registration)
}

/// Registers the notification, reads the flag of the start, answers started and then reads the flag after each notification.
/// The notification is registered again before each read, so a change during the read signals the next wait.
fn watch(started: mpsc::Sender<Result<bool, String>>) {
    let registration = match register() {
        Ok(registration) => registration,
        Err(error) => {
            if started.send(Err(error)).is_err() {
                log_error(
                    "application appearance",
                    "the start of the watch has no receiver",
                );
            }
            return;
        }
    };
    let dark = dark_of_light_theme(read_light_theme(Some(registration.key)));
    let ended = dark.is_err();
    if started.send(dark).is_err() || ended {
        return;
    }
    loop {
        // SAFETY: the event lives while the registration lives.
        let waited = unsafe { WaitForSingleObject(registration.event, INFINITE) };
        if waited != WAIT_OBJECT_0 {
            log_error(
                "application appearance",
                format!(
                    "WaitForSingleObject: {:#x}: {}",
                    waited.0,
                    ::windows::core::Error::from_thread()
                ),
            );
            return;
        }
        if let Err(error) = registration.notify() {
            log_error("application appearance", error);
            return;
        }
        match dark_of_light_theme(read_light_theme(Some(registration.key))) {
            Ok(dark) => {
                if let Err(error) = post(Box::new(move || {
                    WATCH.with(|watch| match watch.borrow_mut().as_mut() {
                        Some(watch) => watch.read(dark),
                        None => {
                            panic!("an appearance change arrived before the start of the watch")
                        }
                    })
                })) {
                    log_error("application appearance", error);
                }
            }
            Err(error) => log_error("application appearance", error),
        }
    }
}

#[cfg(test)]
#[path = "application_appearance_test.rs"]
mod tests;
