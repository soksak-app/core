use super::*;

use crate::event_record::buffered_events;

// Activation asks the system for the foreground, which the system refuses a process that is not in front; the refusal is recorded,
// and a foreground that the system gave is not.
// contract: platform.windows.input.refused-foreground-is-recorded
#[test]
fn a_refused_foreground_is_recorded_and_a_given_one_is_not() {
    let from = buffered_events().len();
    foreground_asked(true);
    foreground_asked(false);
    let texts: Vec<serde_json::Value> = buffered_events()[from..]
        .iter()
        .filter(|(name, fields)| name == "native.record.info" && fields["where"] == "activation")
        .map(|(_, fields)| fields["text"].clone())
        .collect();
    assert_eq!(texts, ["the system refused the foreground"]);
}
