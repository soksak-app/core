//! The length in characters of a tab report, of a notice and of a group counts Unicode scalar values
//! ([tab reports](../../../docs/spec/plugins.md#tab-reports), [notices](../../../docs/spec/notifications.md#notices),
//! [groups](../../../docs/spec/groups.md#commands)): each limit and
//! each cut of `docs/spec/cases/text-lengths.json` on the checks of the gpuikit workbench. The workbench serves no `tab.title` and no
//! `tab.footer` yet, so those limits are checked as refused calls.

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    card_commands::group_request,
    layout::groups::group_name,
    notices::Notice,
    settings_sets::validate_sidebars,
    tab_errors,
    toasts::notice_line,
    view_calls::{Route, route},
};

fn cases() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/text-lengths.json"
    );
    let text = std::fs::read_to_string(path).expect("read text-lengths.json");
    serde_json::from_str(&text).expect("text-lengths.json is JSON")
}

/// stored returns a stored notice entry whose field name holds text, which `Notice::read` checks.
fn stored(name: &str, text: &str) -> Value {
    let mut entry = json!({"id": "n-1", "kind": "info", "title": "t", "text": "", "source": {"kind": "core"}, "actions": [],
        "at": "2026-12-09T10:00:00+09:00", "count": 1, "read": false});
    match name {
        "notice.title" => entry["title"] = json!(text),
        "notice.text" => entry["text"] = json!(text),
        _ => entry["actions"] = json!([{"label": text, "command": "core.app.quit"}]),
    }
    entry
}

/// accepted returns whether the check of the limit name accepts text, or None for a call that the workbench does not serve.
fn accepted(name: &str, text: &str) -> Option<bool> {
    match name {
        "tab.title" | "tab.footer" => None,
        "tab.error" => Some(tab_errors::reported(&json!(text)).is_ok()),
        "notice.title" | "notice.text" | "notice.action.label" => {
            Some(Notice::read(&stored(name, text)).is_ok())
        }
        // The name that `core.group.rename` and a group of `core.layout.plan` take, and the request of `core.group.create`.
        "group.name" => Some(group_name(text).is_ok()),
        "group.request" => Some(group_request(Some(&json!(text))).is_some_and(|read| read.is_ok())),
        // The title of a sidebar set, which the check of the sets reads after `core.settings.sets.update` changes it.
        "settings.set.title" => {
            let sets = json!([{"id": "set-1", "title": text, "sections": [], "layout": "list"}]);
            Some(validate_sidebars(&sets, &json!([]), "lengths", None).is_ok())
        }
        other => panic!("the limit {other} has no check in the gpuikit workbench"),
    }
}

#[test]
fn each_limit_of_a_tab_report_and_of_a_notice_counts_unicode_scalar_values() {
    let cases = cases();
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    for limit in cases["limits"].as_array().expect("limits") {
        // default: each limit names itself and its bounds.
        let name = limit["name"].as_str().unwrap_or_default();
        let (min, max) = (
            limit["min"].as_u64().unwrap_or_default() as usize,
            limit["max"].as_u64().unwrap_or_default() as usize,
        );
        if accepted(name, "a").is_none() {
            assert!(
                matches!(route(name), Route::Refused(_)),
                "{name} is served without a check of its length"
            );
            continue;
        }
        for character in ["a", wide] {
            assert_eq!(
                accepted(name, &character.repeat(max)),
                Some(true),
                "{name} refuses {max} of {character}"
            );
            assert_eq!(
                accepted(name, &character.repeat(max + 1)),
                Some(false),
                "{name} accepts {} of {character}",
                max + 1
            );
        }
        if min > 0 {
            assert_eq!(
                accepted(name, &"a".repeat(min - 1)),
                Some(false),
                "{name} accepts {} characters",
                min - 1
            );
        }
    }
}

#[test]
fn the_cut_of_a_refused_save_keeps_whole_scalar_values() {
    let cases = cases();
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    for refusal in cases["refusals"].as_array().expect("refusals") {
        // default: each refusal names its prefix, its count and the characters it keeps.
        let prefix = refusal["prefix"].as_str().unwrap_or_default();
        let (count, keep) = (
            refusal["count"].as_u64().unwrap_or_default() as usize,
            refusal["keep"].as_u64().unwrap_or_default() as usize,
        );
        assert_eq!(
            prefix, "저장하지 못했습니다 · save: ",
            "the save refusal of the workbench names the command save"
        );
        let shown = tab_errors::save_failed("save", &wide.repeat(count));
        let ellipsis = if keep < count { "…" } else { "" };
        assert_eq!(
            shown.text,
            format!("{prefix}{}{ellipsis}", wide.repeat(keep)),
            "a cause of {count} characters"
        );
    }
}

#[test]
fn the_title_and_the_text_of_an_error_line_count_scalar_values() {
    let cases = cases();
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    for line in cases["errorLines"].as_array().expect("errorLines") {
        // default: each line names its count, its title and its text in characters.
        let [count, title, text] =
            ["count", "title", "text"].map(|key| line[key].as_u64().unwrap_or_default() as usize);
        assert_eq!(
            notice_line(&wide.repeat(count)),
            (wide.repeat(title), wide.repeat(text)),
            "a line of {count} characters"
        );
    }
}
