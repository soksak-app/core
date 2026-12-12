//! The shared cases of the text of the end of a login (`docs/spec/cases/until-texts.json`,
//! [accounts](../../../docs/spec/plugins.md#accounts)): an account row writes its until in the time zone of the system as
//! `YYYY. MM. DD. HH:mm` with a 24-hour clock, as the design does.

use jiff::tz::TimeZone;
use serde_json::Value;
use soksak_workbench_gpuikit::accounts::until_text;

#[test]
fn an_until_is_written_in_its_zone_as_the_shared_cases_do() {
    let path = format!(
        "{}/../../docs/spec/cases/until-texts.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the shared cases"))
            .expect("the JSON of the cases");
    for item in file["cases"].as_array().expect("the cases") {
        let (until, zone, text) = (
            item["until"].as_str().unwrap(),
            item["zone"].as_str().unwrap(),
            item["text"].as_str().unwrap(),
        );
        let tz = TimeZone::get(zone).unwrap_or_else(|error| panic!("the zone {zone}: {error}"));
        assert_eq!(until_text(until, &tz), text, "{until} in {zone}");
    }
}
