//! The deep links of the Linux implementation. A desktop opens an address of a URL scheme with the application that the
//! desktop entry of the scheme names. With `DBusActivatable=true` in that entry, the desktop calls the method `Open` of the
//! interface `org.freedesktop.Application` on the session bus under the application identifier, which starts the
//! application through its D-Bus service file when it does not run (Desktop Entry Specification, D-Bus Activation). The
//! application arguments accept no address (docs/spec/hosts.md#application-arguments), so the host receives every link through
//! the D-Bus call, the link that starts the application and every link that arrives while it runs.
//!
//! `GApplication` of GIO implements `org.freedesktop.Application`: with `G_APPLICATION_HANDLES_OPEN` it answers `Open` with
//! its signal `open`, whose files carry the addresses as given (a `GFile` of an unknown scheme keeps its address), on the
//! main context that was the default one at its registration.

use gtk::gio;
use gtk::gio::prelude::*;

/// How the registration of the deep links ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Registration {
    /// This process owns the application identifier on the session bus and receives the deep links.
    Primary,
    /// Another process of the session owns the application identifier, so the deep links go to that process.
    Remote,
}

/// Registers the application under id on the session bus and calls opened with each address of the `Open` calls of the
/// desktop. The returned application holds the registration for as long as it lives.
pub fn register(
    id: &str,
    opened: impl Fn(String) + 'static,
) -> Result<(gio::Application, Registration), String> {
    let application = gio::Application::new(Some(id), gio::ApplicationFlags::HANDLES_OPEN);
    application.connect_open(move |_, files, _hint| {
        for file in files {
            opened(file.uri().to_string());
        }
    });
    // An Activate call starts the application without an address, which needs no action of the host after its start, as
    // the launch of the application without a link needs none on macOS.
    application.connect_activate(|_| {
        soksak_host::application_log::log_info(
            "deep link",
            "the session bus activated the application without an address",
        );
    });
    application
        .register(gio::Cancellable::NONE)
        .map_err(|error| {
            format!("the application {id} is not registered on the session bus: {error}")
        })?;
    let registration = if application.is_remote() {
        Registration::Remote
    } else {
        Registration::Primary
    };
    Ok((application, registration))
}
