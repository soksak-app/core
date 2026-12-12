use super::command_names;

// contract: settings.secret.host-calls
#[test]
fn the_secret_host_calls_are_registered_commands() {
    for command in [
        "secret_set",
        "secret_get",
        "secret_delete",
        "account_key_set",
        "account_key_get",
        "account_key_delete",
    ] {
        assert!(
            command_names().contains(&command),
            "{command} is not registered"
        );
    }
}
