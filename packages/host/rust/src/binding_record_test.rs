use super::kept_argument;

// contract: settings.secret.host-calls, binding.record.secret-value-is-not-kept
#[test]
fn the_value_of_a_secret_setting_is_not_kept_in_the_call_event() {
    assert!(!kept_argument("secret_set", "value"));
    assert!(kept_argument("secret_set", "plugin"));
    assert!(kept_argument("secret_set", "key"));
    assert!(kept_argument("secret_get", "key"));
    assert!(kept_argument("exposure_reply", "value"));
    assert!(!kept_argument("exposure_reply", "cids"));
}
