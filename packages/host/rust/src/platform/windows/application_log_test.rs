use super::*;

use crate::event_record::buffered_events;

// A failure and a note of the Windows platform are stored as the records of the native layer, with their place and their text.
// contract: platform.windows.records-are-native-records
#[test]
fn a_failure_and_a_note_are_native_records() {
    let from = buffered_events().len();
    log_error("platform records test", "the failure");
    log_info("platform records test", "the note");
    let records: Vec<(String, serde_json::Value)> = buffered_events()[from..]
        .iter()
        .filter(|(_, fields)| fields["where"] == "platform records test")
        .cloned()
        .collect();
    assert_eq!(
        records,
        [
            (
                "native.record.error".to_string(),
                json!({"where": "platform records test", "text": "the failure"})
            ),
            (
                "native.record.info".to_string(),
                json!({"where": "platform records test", "text": "the note"})
            ),
        ]
    );
}
