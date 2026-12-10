//! The length in characters of a tab report, of a notice, of a group, of a card badge, of an account status, of a sidebar set, of a
//! setting value and of an address counts Unicode scalar values ([tab reports](../../../docs/spec/plugins.md#tab-reports),
//! [notices](../../../docs/spec/notifications.md#notices), [groups](../../../docs/spec/groups.md#commands),
//! [owned groups](../../../docs/spec/groups.md#owned-groups), [accounts](../../../docs/spec/plugins.md#accounts),
//! [controls](../../../docs/spec/settings.md#controls),
//! [opening an address](../../../docs/spec/cli.md#opening-an-address)): each limit and
//! each cut of `docs/spec/cases/text-lengths.json` on the checks of the gpuikit workbench. A limit of a call that the workbench does
//! not serve is checked as a refused call.

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    accounts::read_status,
    binder::{audit_text, item_text},
    card_badge::badge_text,
    card_commands::group_request,
    layout::groups::{GroupOptions, GroupTree, group_name},
    notices::Notice,
    program_state::program_value,
    settings_plugins::{Form, PluginSetting},
    settings_sets::validate_sidebars,
    tab_errors,
    tab_texts,
    toasts::notice_line,
    url_open,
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
        "tab.title" | "tab.footer" => Some(tab_texts::reported(name, &json!(text)).is_ok()),
        "tab.error" => Some(tab_errors::reported(&json!(text)).is_ok()),
        "notice.title" | "notice.text" | "notice.action.label" => {
            Some(Notice::read(&stored(name, text)).is_ok())
        }
        // The name that `core.group.rename` and a group of `core.layout.plan` take, and the request of `core.group.create`.
        "group.name" => Some(group_name(text).is_ok()),
        "group.request" => Some(group_request(Some(&json!(text))).is_some_and(|read| read.is_ok())),
        // A name of the choices of a stored owned group, which the reading of the stored layout checks, and the text of
        // `core.card.badge`.
        "group.choices" => Some(choices_read(text)),
        "card.badge" => Some(badge_text(&json!(text)).is_ok()),
        // The source of a login and the label of a usage line that the status program of an account prints.
        "account.source" => Some(status_read(
            json!({"login": true, "source": text, "until": null, "usage": []}),
        )),
        "account.usage.label" => Some(status_read(
            json!({"login": null, "source": null, "until": null,
            "usage": [{"label": text, "used": 0, "resets": null}]}),
        )),
        // The title of a sidebar set, which the check of the sets reads after `core.settings.sets.update` changes it.
        "settings.set.title" => {
            let sets = json!([{"id": "set-1", "title": text, "sections": [], "layout": "list"}]);
            Some(validate_sidebars(&sets, &json!([]), "lengths", None).is_ok())
        }
        // The value of a Text setting of a declared maxLength of 40, of an address and of a Folder setting.
        "settings.value.text" => Some(value_accepted(Form::Text(40), text)),
        "settings.value.address" => Some(value_accepted(Form::Address, text)),
        "settings.value.folder" => Some(value_accepted(Form::Folder, text)),
        // The address of `core.url.open`.
        "url.open" => Some(url_open::check_url(text).is_ok()),
        // The app of a program state value.
        "program.app" => {
            Some(program_value(&json!({"state": "idle", "pid": null, "app": text})).is_ok())
        }
        // The host library checks the title and the body of a notification request (host-rust replays them).
        "notifications.request.title" | "notifications.request.body" => None,
        other => panic!("the limit {other} has no check in the gpuikit workbench"),
    }
}

/// The limits that the workbench does not check: the host library holds the URL that the host opens and the URL of a deep
/// link, the manifest reader of the SDK checks the head title of a core page with its core option, and sok checks the
/// description of its agent skill and the descriptions of a registry index, and the host checks the label of a tab state
/// entry that it stores.
const OTHER_LIMITS: [&str; 6] = [
    "url.link",
    "url.deep-link",
    "settings.page.title",
    "skill.description",
    "registry.description",
    "tab.state.label",
];

/// status_read returns whether the reader of a status run accepts the printed status, from a run that exited 0 with its whole
/// output ([accounts](../../../docs/spec/plugins.md#accounts)).
fn status_read(status: Value) -> bool {
    let reply = json!({"code": 0, "stdout": status.to_string(), "stderr": "", "truncated": {"stdout": false, "stderr": false}});
    read_status(&reply).is_ok()
}

/// choices_read returns whether the reading of a stored layout accepts a name text of the choices of an owned group: its root is the
/// group card-3 of card-1 and card-2, owned by the tab tab-1 with the choices text and b
/// ([storage](../../../docs/spec/groups.md#storage)).
fn choices_read(text: &str) -> bool {
    let layout = json!({
        "state": {"root": {"box": "card-3", "data": {"name": "g", "leader": "card-1", "owner": "tab-1", "choices": [text, "b"]},
            "inner": {"cut": "x", "kids": [
                {"share": 0.5, "node": {"card": "card-1"}}, {"share": 0.5, "node": {"card": "card-2"}},
            ]}}},
        "leader": "card-3", "lastCard": 3,
    });
    let options = json!({"gap": 12, "minWidth": 40, "minHeight": 40, "width": 1200, "height": 800});
    GroupTree::read(
        &layout,
        &options,
        GroupOptions {
            head: 30.,
            seam: false,
        },
    )
    .is_ok()
}

/// value_accepted returns whether a plugin setting of form accepts text as its value.
fn value_accepted(form: Form, text: &str) -> bool {
    let setting = PluginSetting {
        key: "probe.value".to_string(),
        form,
        default: json!(""),
    };
    setting.check(&json!(text)).is_ok()
}

#[test]
fn each_limit_of_a_tab_report_and_of_a_notice_counts_unicode_scalar_values() {
    let cases = cases();
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    for limit in cases["limits"].as_array().expect("limits") {
        // default: each limit names itself and its bounds.
        let name = limit["name"].as_str().unwrap_or_default();
        if OTHER_LIMITS.contains(&name) {
            continue;
        }
        let (min, max) = (
            limit["min"].as_u64().unwrap_or_default() as usize,
            limit["max"].as_u64().unwrap_or_default() as usize,
        );
        // default: a limit without a prefix starts its texts with the character.
        let prefix = limit["prefix"].as_str().unwrap_or_default();
        // The text of count characters of the limit: its prefix, then the character.
        let text_of = |character: &str, count: usize| {
            format!(
                "{prefix}{}",
                character.repeat(count - prefix.chars().count())
            )
        };
        if accepted(name, "a").is_none() {
            assert!(
                matches!(route(name), Route::Refused(_)),
                "{name} is served without a check of its length"
            );
            continue;
        }
        for character in ["a", wide] {
            assert_eq!(
                accepted(name, &text_of(character, max)),
                Some(true),
                "{name} refuses {max} of {character}"
            );
            assert_eq!(
                accepted(name, &text_of(character, max + 1)),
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

/// The cases "elementTexts": the text of an element item of a window snapshot keeps its first characters, Unicode scalar values
/// ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
#[test]
fn the_text_of_an_element_item_is_cut_at_whole_scalar_values() {
    let cases = cases();
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    let texts = cases["elementTexts"].as_array().expect("elementTexts");
    assert!(!texts.is_empty(), "text-lengths.json holds no elementTexts");
    for item in texts {
        // default: each case names its count and the characters it keeps.
        let count = item["count"].as_u64().unwrap_or_default() as usize;
        let keep = item["keep"].as_u64().unwrap_or_default() as usize;
        for character in ["a", wide] {
            assert_eq!(
                item_text(&character.repeat(count)),
                character.repeat(keep),
                "{count} of {character}"
            );
        }
    }
}

/// The label of an element of the audit is trimmed and cut to its first 40 characters, a character being a Unicode scalar value
/// ([user interface](../../../docs/spec/exposure.md#user-interface)).
#[test]
fn the_label_of_an_element_of_the_audit_is_cut_at_whole_scalar_values() {
    let cases = cases();
    let labels = cases["labelTexts"].as_array().expect("labelTexts");
    assert!(!labels.is_empty(), "text-lengths.json holds no labelTexts");
    let wide = cases["character"].as_str().unwrap_or_default();
    for item in labels {
        let count = item["count"].as_u64().unwrap_or_default() as usize;
        let keep = item["keep"].as_u64().unwrap_or_default() as usize;
        for character in ["a", wide] {
            let label = format!("  {}  ", character.repeat(count));
            assert_eq!(audit_text(&label), character.repeat(keep), "{count} of {character}");
        }
    }
}
