//! The system notifications of a window ([tab reports](../../../docs/spec/plugins.md#tab-reports)): a notice with `system: true` of a
//! tab that is not visible, or of a page, is posted through the notification center of the operating system, a later notice of the
//! same tab or page replaces it, showing the tab removes it, and `core.notifications` reports `{authorization, error, posted}`.

use serde_json::json;
use soksak_workbench_gpuikit::system_notices::SystemNotices;

#[test]
fn a_kept_notice_is_posted_once_and_removed_when_it_leaves() {
    let mut notices = SystemNotices::default();
    assert_eq!(
        notices.status(),
        json!({"authorization": "notDetermined", "error": null, "posted": []})
    );
    notices.keep("a1", "Draft", "Saved\nall files");
    assert_eq!(
        notices.sync(),
        vec![("notify", json!({"surface": "a1", "title": "Draft", "body": "Saved\nall files"}))]
    );
    assert_eq!(notices.sync(), vec![], "a posted notice is posted once");
    notices.posted("a1");
    notices.posted("z9");
    assert_eq!(
        notices.status(),
        json!({"authorization": "notDetermined", "error": null, "posted": ["a1"]}),
        "only a notice that the window posted is accepted"
    );
    notices.keep("a1", "Draft", "Failed");
    assert_eq!(
        notices.sync(),
        vec![("notify", json!({"surface": "a1", "title": "Draft", "body": "Failed"}))],
        "a later notice of the tab replaces its notification"
    );
    notices.clear_visible(|tab| tab == "a1");
    assert_eq!(
        notices.sync(),
        vec![("notificationRemove", json!({"surface": "a1"}))],
        "showing the tab removes its notification"
    );
    assert_eq!(
        notices.status(),
        json!({"authorization": "notDetermined", "error": null, "posted": []})
    );
}

#[test]
fn the_state_and_the_failures_of_the_center_show_in_the_status() {
    let mut notices = SystemNotices::default();
    assert_eq!(
        notices.take_state(&json!({"authorization": "denied", "error": null})),
        Ok(())
    );
    notices.failed("post", "the center refused it");
    assert_eq!(
        notices.status(),
        json!({"authorization": "denied", "error": "post: the center refused it", "posted": []})
    );
    assert_eq!(
        notices.take_state(&json!({"authorization": "sometimes"})),
        Err("notification state {\"authorization\":\"sometimes\"} names no authorization of notDetermined, denied, authorized, provisional or off".to_string())
    );
}

/// The body of a system notice is its title and its text on the next line, and the title alone for a notice without a text.
#[test]
fn the_body_of_a_notice_is_its_title_and_its_text() {
    assert_eq!(
        SystemNotices::body(&json!({"kind": "info", "title": "Saved", "text": "all"})),
        "Saved\nall"
    );
    assert_eq!(
        SystemNotices::body(&json!({"kind": "info", "title": "Saved"})),
        "Saved"
    );
}
