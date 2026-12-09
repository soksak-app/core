//! The length in characters of the URL that the host opens, of the URL of a deep link, of the folder value of a grant, of the
//! label of a tab state entry and of the title and the body of a system notification counts Unicode scalar values
//! ([opening links](../../../../docs/spec/plugins.md#opening-links), [deep links](../../../../docs/spec/native-host.md),
//! [requests](../../../../docs/spec/sidecars.md#requests), [tab reports](../../../../docs/spec/plugins.md#tab-reports)): the
//! limits `url.link`, `url.deep-link`, `settings.value.folder`, `tab.state.label`, `notification.title` and
//! `notification.body` of `docs/spec/cases/text-lengths.json` on the checks of the host library. The grant checks only the
//! longest folder value; an empty value is a folder that is not set.

use serde_json::{Value, json};
use soksak_host::{
    deep_link::parse_deep_link,
    link::validate_link,
    notifications::{NotificationRequest, validate_notification},
    sidecar_grant::check_grant_value_length,
    workspace::check_tab_state_entry,
};

/// The check of a text limit of the host: whether it accepts the text.
type Check = fn(&str) -> bool;

/// Checks each text limit of the host with the letter a and with a character outside the basic plane, after the prefix of the
/// limit.
#[test]
fn each_url_limit_of_the_host_counts_unicode_scalar_values() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/text-lengths.json"
    );
    let cases: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("read text-lengths.json"))
            .expect("text-lengths.json is JSON");
    let checks: [(&str, Check); 6] = [
        ("url.link", |text| validate_link(text).is_ok()),
        ("url.deep-link", |text| parse_deep_link(text).is_ok()),
        ("settings.value.folder", |text| {
            check_grant_value_length("probe", "folder", text).is_ok()
        }),
        ("tab.state.label", |text| {
            let entry = json!({"kept": true, "label": text});
            check_tab_state_entry("tab-1", entry.as_object().expect("an object")).is_ok()
        }),
        ("notification.title", |text| notification(text, "b")),
        ("notification.body", |text| notification("t", text)),
    ];
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    let mut held = 0;
    for limit in cases["limits"].as_array().expect("limits") {
        // default: each limit names itself, its maximum and its prefix, which is empty without one.
        let name = limit["name"].as_str().unwrap_or_default();
        let Some((_, accepts)) = checks.iter().find(|(held_name, _)| *held_name == name) else {
            continue;
        };
        held += 1;
        let max = limit["max"].as_u64().unwrap_or_default() as usize;
        let prefix = limit["prefix"].as_str().unwrap_or_default();
        // The text of count characters of the limit: its prefix, then the character.
        let text_of = |character: &str, count: usize| {
            format!(
                "{prefix}{}",
                character.repeat(count - prefix.chars().count())
            )
        };
        for character in ["a", wide] {
            assert!(
                accepts(&text_of(character, max)),
                "{name} refuses {max} of {character}"
            );
            assert!(
                !accepts(&text_of(character, max + 1)),
                "{name} accepts {} of {character}",
                max + 1
            );
        }
    }
    assert_eq!(
        held,
        checks.len(),
        "text-lengths.json holds {held} of the text limits of the host"
    );
}

/// notification returns whether the host accepts the post of a system notification of a surface with title and body.
fn notification(title: &str, body: &str) -> bool {
    let request = NotificationRequest {
        surface: "surface-1".to_string(),
        title: title.to_string(),
        body: body.to_string(),
    };
    validate_notification(&request, false).is_ok()
}
