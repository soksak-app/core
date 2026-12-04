use super::*;

// A capture request of the diagnostic build asks the endpoint for a still image of the window once.
// contract: cli.diagnostics.capture-only-in-diagnostic-builds
#[test]
fn the_capture_request_is_a_diagnostic_command() {
    let request = capture("main".to_string());
    assert_eq!(request.method, "diagnostics.capture.still");
    assert_eq!(
        request.params.map(Value::Object),
        Some(serde_json::json!({"window": "main"}))
    );
    assert!(matches!(request.mode, Mode::Once));
    assert_eq!(request.field, None);
}
