//! The shared cases of the text of an instant of an account row (`docs/spec/cases/account-times.json`,
//! [accounts](../../../docs/spec/plugins.md#accounts)): an account row writes its until and the resets of its usage lines in the time
//! zone of the system as `YYYY. MM. DD. HH:mm` with a 24-hour clock, as the design writes an instant.

use jiff::tz::TimeZone;
use serde_json::{Value, json};
use soksak_workbench_gpuikit::accounts::{instant_text, usage_line};

#[test]
fn an_until_and_a_resets_are_written_in_their_zone_as_the_shared_cases_do() {
    let path = format!(
        "{}/../../docs/spec/cases/account-times.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the shared cases"))
            .expect("the JSON of the cases");
    for item in file["cases"].as_array().expect("the cases") {
        let (until, zone, text) = (
            item["instant"].as_str().unwrap(),
            item["zone"].as_str().unwrap(),
            item["text"].as_str().unwrap(),
        );
        let tz = TimeZone::get(zone).unwrap_or_else(|error| panic!("the zone {zone}: {error}"));
        assert_eq!(instant_text(until, &tz), text, "{until} in {zone}");
        let usage = json!({"label": "5시간", "used": 42, "resets": until});
        assert_eq!(
            usage_line(&usage, &tz),
            format!("5시간 42% · {text} 초기화"),
            "the resets {until} in {zone}"
        );
    }
}
