//! The length in characters of the address that `sok open` takes, of the description of the agent skill and of a description
//! of a registry index counts Unicode scalar values
//! ([opening an address](../../../../docs/spec/cli.md#opening-an-address),
//! [agent skill](../../../../docs/spec/cli.md#agent-skill), [installation](../../../../docs/spec/installation.md)): the limits `url.open`, `skill.description` and `registry.description`
//! of `docs/spec/cases/text-lengths.json` on the checks of `sok`, and the cases `describeValues` on the cut of a status value
//! of the [window description](../../../../docs/spec/cli.md#window-description).

use serde_json::Value;

use super::check_url;
use crate::agent_window::{DESCRIBE_VALUE_CHARS, value_text};

/// The check of a text limit of `sok`: whether it accepts the text.
type Check = fn(&str) -> bool;

/// Checks each text limit of `sok` with the letter a and with a character outside the basic plane, after the prefix of the
/// limit.
// contract: text-limits.sok.limits-count-scalar-values
#[test]
fn the_text_limits_of_sok_count_unicode_scalar_values() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/text-lengths.json"
    );
    let cases: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("read text-lengths.json"))
            .expect("text-lengths.json is JSON");
    let checks: [(&str, Check); 3] = [
        ("url.open", check_url),
        ("skill.description", |text| {
            let skill = format!("---\nname: soksak\ndescription: {text}\n---\n");
            crate::agents::check_agent_sources(&skill, r#"{"instructions": ""}"#).is_ok()
        }),
        ("registry.description", |text| {
            crate::install::check_description("index", Some(&Value::from(text))).is_ok()
        }),
    ];
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    let mut held = 0;
    for limit in cases["limits"].as_array().expect("limits") {
        // default: each limit names itself, its minimum, its maximum and its prefix, which is empty without one.
        let name = limit["name"].as_str().unwrap_or_default();
        let Some((_, accepts)) = checks.iter().find(|(held_name, _)| *held_name == name) else {
            continue;
        };
        held += 1;
        let min = limit["min"].as_u64().unwrap_or_default() as usize;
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
        if min > 0 {
            assert!(
                !accepts(&"a".repeat(min - 1)),
                "{name} accepts {} characters",
                min - 1
            );
        }
    }
    assert_eq!(
        held,
        checks.len(),
        "text-lengths.json holds {held} of the text limits of sok"
    );
}

/// Checks the cases `describeValues`: the compact window description cuts the JSON text of a status value to its first
/// characters, Unicode scalar values, with `cut` when it was cut
/// ([window description](../../../../docs/spec/cli.md#window-description)).
// contract: text-limits.sok.limits-count-scalar-values
#[test]
fn the_status_value_of_the_compact_description_is_cut_at_whole_scalar_values() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/text-lengths.json"
    );
    let cases: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("read text-lengths.json"))
            .expect("text-lengths.json is JSON");
    // default: the case names its character.
    let wide = cases["character"].as_str().unwrap_or_default();
    let items = cases["describeValues"].as_array().expect("describeValues");
    assert!(
        !items.is_empty(),
        "text-lengths.json holds no describeValues"
    );
    for item in items {
        // default: each item names its count, what it keeps and whether it is cut.
        let count = item["count"].as_u64().unwrap_or_default() as usize;
        let keep = item["keep"].as_u64().unwrap_or_default() as usize;
        let cut = item["cut"].as_bool().unwrap_or_default();
        for character in ["a", wide] {
            let (value, was_cut) = value_text(&character.repeat(count), DESCRIBE_VALUE_CHARS);
            assert_eq!(
                value,
                character.repeat(keep),
                "{count} of {character} is cut to {} characters, want {keep}",
                value.chars().count()
            );
            assert_eq!(
                was_cut, cut,
                "{count} of {character} gives cut {was_cut}, want {cut}"
            );
        }
    }
}
