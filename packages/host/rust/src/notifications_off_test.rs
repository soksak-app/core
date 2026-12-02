//! Checks --system-notifications off of a diagnostic build (docs/spec/hosts.md#application-arguments): only the value off is
//! accepted, and it turns the system notifications off. The window checks read the authorization off that the host then reports.

use crate::command_line::{apply_arguments, parse_arguments};

fn parse(args: &[&str]) -> crate::command_line::Arguments {
    parse_arguments(args.iter().map(|arg| arg.to_string())).expect("arguments")
}

// contract: host.arguments.system-notifications-off
#[test]
fn system_notifications_off_reports_off_without_the_notification_center() {
    assert_eq!(
        apply_arguments(&parse(&["--system-notifications", "on"])),
        Err("--system-notifications must be off".to_string())
    );
    assert!(!super::turned_off());
    let parsed = parse(&["--system-notifications=off"]);
    assert_eq!(parsed.system_notifications.as_deref(), Some("off"));
    assert_eq!(apply_arguments(&parsed), Ok(()));
    assert!(super::turned_off());
}
