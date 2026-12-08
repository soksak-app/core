//! The system notifications of Windows: each notification of the host is a toast of the application identifier of the process
//! (application_identifier.rs), which the notification center keeps after its popup until the person or the host removes it.
//! Windows names a toast by a tag of at most 64 characters within a group, and an identifier of the host is longer, so the
//! module gives each identifier a tag of its own and keeps the identifier of each posted toast, and in tests and diagnostic
//! builds its title and body. A toast with the tag of a posted toast replaces it. The activation of a toast and the failure of
//! its show arrive on a thread of the system and are delivered to the receiver on the UI thread, as the events of the other
//! systems are.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ::windows::Data::Xml::Dom::XmlDocument;
use ::windows::Foundation::TypedEventHandler;
use ::windows::UI::Notifications::{
    NotificationSetting, ToastFailedEventArgs, ToastNotification, ToastNotificationManager,
    ToastNotifier,
};
use ::windows::Win32::Foundation::ERROR_NOT_FOUND;
use ::windows::core::{HSTRING, IInspectable};
use serde_json::json;

use super::application_identifier;
use super::ui_thread;

/// The group of the toasts of the host.
pub(super) const GROUP: &str = "soksak";

/// Receives one event of the notifications as JSON.
pub(super) type Deliver = Arc<dyn Fn(String) + Send + Sync>;

/// A toast that the host posted and did not remove.
struct Posted {
    tag: String,
    /// The title and the body, which the list of the delivered notifications of the tests and the diagnostic builds reads.
    #[cfg(any(test, feature = "diagnostics"))]
    title: String,
    #[cfg(any(test, feature = "diagnostics"))]
    body: String,
    /// The toast whose activation and failure the module receives: its handlers are delivered while the module holds it.
    _toast: ToastNotification,
}

/// The notifications of the process after their start.
pub(super) struct Center {
    application: HSTRING,
    deliver: Deliver,
    /// Whether a toast shows its popup; a test posts its toasts to the notification center without one.
    popup: bool,
    authorization: &'static str,
    /// The last failure of a show that the system reported after the post, reported with the state.
    error: Option<String>,
    posted: HashMap<String, Posted>,
    next_tag: u64,
}

/// The center of the process: one per process, as the notification source of the other systems.
static CENTER: Mutex<Option<Center>> = Mutex::new(None);

fn center() -> std::sync::MutexGuard<'static, Option<Center>> {
    // default: every change of the center completes under the lock, so a lock that a panicking thread poisoned still holds a
    // complete center; the panic hook records the panic.
    CENTER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The authorization of the host contract for the setting of the toasts of the application.
pub(super) fn authorization(setting: NotificationSetting) -> &'static str {
    if setting == NotificationSetting::Enabled {
        "authorized"
    } else {
        "denied"
    }
}

/// The authorization of the application of notifier. Windows keeps a setting for an application from its first toast on and
/// answers `ERROR_NOT_FOUND` before it, so the person has not decided yet and the authorization is `notDetermined`.
fn current_authorization(notifier: &ToastNotifier) -> Result<&'static str, String> {
    match notifier.Setting() {
        Ok(setting) => Ok(authorization(setting)),
        Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok("notDetermined"),
        Err(error) => Err(format!("the toast setting of the application: {error}")),
    }
}

/// The state event with the authorization and the last failure.
pub(super) fn state_event(authorization: &str, error: Option<&str>) -> String {
    json!({"type": "state", "authorization": authorization, "error": error}).to_string()
}

/// The event of an identifier: `posted` or `activated`.
pub(super) fn identified_event(kind: &str, identifier: &str) -> String {
    json!({"type": kind, "identifier": identifier}).to_string()
}

/// Escapes text for the content of an XML element.
fn escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
        out
    })
}

/// The content of a toast: the generic template with the title as its first line and the body as its second.
pub(super) fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escaped(title),
        escaped(body)
    )
}

fn notifier(application: &HSTRING) -> Result<ToastNotifier, String> {
    ToastNotificationManager::CreateToastNotifierWithId(application)
        .map_err(|error| format!("CreateToastNotifierWithId: {error}"))
}

/// Starts the notifications of application with deliver and reports their state through it.
pub(super) fn start_with(application: &str, deliver: Deliver, popup: bool) -> Result<(), String> {
    let mut center = center();
    if center.is_some() {
        return Err("system notifications are already started".into());
    }
    let application = HSTRING::from(application);
    let authorization = current_authorization(&notifier(&application)?)?;
    *center = Some(Center {
        application,
        deliver: deliver.clone(),
        popup,
        authorization,
        error: None,
        posted: HashMap::new(),
        next_tag: 0,
    });
    drop(center);
    deliver(state_event(authorization, None));
    Ok(())
}

/// Ends the notifications of the process, so a test starts them again.
#[cfg(test)]
pub(super) fn stop() {
    center().take();
}

/// Starts to use the system notifications. Call it on the UI thread; the events are delivered to receive on the UI thread.
pub fn start(receive: Box<dyn Fn(String) + Send + Sync>) -> Result<(), String> {
    let application = application_identifier::get("system notifications")?;
    let receive: Arc<dyn Fn(String) + Send + Sync> = Arc::from(receive);
    let deliver: Deliver = Arc::new(move |event: String| {
        let receive = receive.clone();
        let text = event.clone();
        if let Err(error) = ui_thread::post(Box::new(move || receive(event))) {
            super::application_log::log_error(
                "notifications",
                format!("the event {text} is not delivered to the UI thread: {error}"),
            );
        }
    });
    start_with(application, deliver, true)
}

/// The failure of the show of the toast of identifier, which the system reports after the post.
fn show_failed(identifier: &str, args: Option<&ToastFailedEventArgs>) {
    let reason = match args.map(ToastFailedEventArgs::ErrorCode) {
        Some(Ok(code)) => format!("post {identifier}: toast: HRESULT {:#010x}", code.0 as u32),
        Some(Err(error)) => format!(
            "post {identifier}: the failure is unknown: ErrorCode: HRESULT {:#010x}",
            error.code().0 as u32
        ),
        None => format!("post {identifier}: the system reported no failure"),
    };
    let mut guard = center();
    let Some(center) = guard.as_mut() else {
        return;
    };
    center.error = Some(reason.clone());
    let (deliver, event) = (
        center.deliver.clone(),
        state_event(center.authorization, Some(&reason)),
    );
    drop(guard);
    deliver(event);
}

/// The activation of the toast of identifier, which is delivered while the host has not removed it.
fn activated(identifier: &str) {
    let guard = center();
    let Some(center) = guard.as_ref() else {
        return;
    };
    if !center.posted.contains_key(identifier) {
        return;
    }
    let deliver = center.deliver.clone();
    drop(guard);
    deliver(identified_event("activated", identifier));
}

/// Posts or replaces the notification of identifier. Call it on the UI thread.
pub fn post(identifier: &str, title: &str, body: &str) -> Result<(), String> {
    // The lock is released before the system calls, so an event that the system delivers during the show takes it.
    let (tag, application, popup) = {
        let mut guard = center();
        let center = guard
            .as_mut()
            .ok_or("system notifications must be started before they are used")?;
        let tag = match center.posted.get(identifier) {
            Some(posted) => posted.tag.clone(),
            None => {
                center.next_tag += 1;
                format!("n{}", center.next_tag)
            }
        };
        (tag, center.application.clone(), center.popup)
    };
    fn failure(stage: &'static str) -> impl Fn(::windows::core::Error) -> String {
        move |error| format!("post: {stage}: {error}")
    }
    let document = XmlDocument::new().map_err(failure("XmlDocument"))?;
    document
        .LoadXml(&HSTRING::from(toast_xml(title, body)))
        .map_err(failure("LoadXml"))?;
    let toast = ToastNotification::CreateToastNotification(&document)
        .map_err(failure("CreateToastNotification"))?;
    toast
        .SetTag(&HSTRING::from(tag.as_str()))
        .map_err(failure("Tag"))?;
    toast
        .SetGroup(&HSTRING::from(GROUP))
        .map_err(failure("Group"))?;
    if !popup {
        toast
            .SetSuppressPopup(true)
            .map_err(failure("SuppressPopup"))?;
    }
    let pressed = identifier.to_string();
    toast
        .Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, _| {
                activated(&pressed);
                Ok(())
            },
        ))
        .map_err(failure("Activated"))?;
    let shown = identifier.to_string();
    toast
        .Failed(
            &TypedEventHandler::<ToastNotification, ToastFailedEventArgs>::new(move |_, args| {
                show_failed(&shown, args.as_ref());
                Ok(())
            }),
        )
        .map_err(failure("Failed"))?;
    let notifier = notifier(&application)?;
    notifier.Show(&toast).map_err(failure("Show"))?;
    // The first toast of the application makes Windows keep a setting for it, so the authorization is read again.
    let authorization = current_authorization(&notifier)?;
    let mut guard = center();
    let center = guard
        .as_mut()
        .ok_or("system notifications ended during the post")?;
    center.posted.insert(
        identifier.to_string(),
        Posted {
            tag,
            #[cfg(any(test, feature = "diagnostics"))]
            title: title.to_string(),
            #[cfg(any(test, feature = "diagnostics"))]
            body: body.to_string(),
            _toast: toast,
        },
    );
    let changed = (center.authorization != authorization).then(|| {
        center.authorization = authorization;
        state_event(authorization, center.error.as_deref())
    });
    let deliver = center.deliver.clone();
    drop(guard);
    deliver(identified_event("posted", identifier));
    if let Some(state) = changed {
        deliver(state);
    }
    Ok(())
}

/// Removes the notification of identifier from the notification center. An identifier that is not posted changes nothing.
/// Call it on the UI thread.
pub fn remove(identifier: &str) -> Result<(), String> {
    let mut guard = center();
    let center = guard
        .as_mut()
        .ok_or("system notifications must be started before they are used")?;
    let Some(posted) = center.posted.get(identifier) else {
        return Ok(());
    };
    ToastNotificationManager::History()
        .and_then(|history| {
            history.RemoveGroupedTagWithId(
                &HSTRING::from(posted.tag.as_str()),
                &HSTRING::from(GROUP),
                &center.application,
            )
        })
        .map_err(|error| format!("remove {identifier}: {error}"))?;
    center.posted.remove(identifier);
    Ok(())
}

/// The notifications that the host posted and that the notification center still shows, as [{identifier, title, body}] in
/// the order of the history of the center.
#[cfg(any(test, feature = "diagnostics"))]
pub(super) fn delivered_list() -> Result<String, String> {
    let guard = center();
    let center = guard
        .as_ref()
        .ok_or("system notifications must be started before they are used")?;
    let failure = |error: ::windows::core::Error| format!("notification history: {error}");
    let history = ToastNotificationManager::History()
        .and_then(|history| history.GetHistoryWithId(&center.application))
        .map_err(failure)?;
    let mut list = Vec::new();
    for index in 0..history.Size().map_err(failure)? {
        let toast = history.GetAt(index).map_err(failure)?;
        if toast.Group().map_err(failure)? != GROUP {
            continue;
        }
        let tag = toast.Tag().map_err(failure)?;
        if let Some((identifier, posted)) = center
            .posted
            .iter()
            .find(|(_, posted)| tag == posted.tag.as_str())
        {
            list.push(
                json!({"identifier": identifier, "title": posted.title, "body": posted.body}),
            );
        }
    }
    Ok(serde_json::Value::Array(list).to_string())
}

/// Gives done the notifications that the notification center still shows, on the UI thread after this call.
#[cfg(feature = "diagnostics")]
pub fn delivered(done: Box<dyn FnOnce(String) + Send>) -> Result<(), String> {
    let list = delivered_list()?;
    ui_thread::post(Box::new(move || done(list)))
}

#[cfg(test)]
#[path = "notifications_test.rs"]
mod tests;
