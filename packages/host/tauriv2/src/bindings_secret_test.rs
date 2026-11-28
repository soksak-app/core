use super::command_names;

const RUNTIME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../apps/tauriv2/runtime/index.js"
);

// contract: settings.secret.host-calls
#[test]
fn the_secret_host_calls_are_registered_commands() {
    for command in ["secret_set", "secret_get", "secret_delete"] {
        assert!(
            command_names().contains(&command),
            "{command} is not registered"
        );
    }
}

// contract: settings.secret.host-calls
#[test]
fn the_runtime_maps_each_secret_host_call_to_its_command() {
    let source = std::fs::read_to_string(RUNTIME).expect("runtime file is readable");
    for (call, command) in [
        ("secretSet", "secret_set"),
        ("secretGet", "secret_get"),
        ("secretDelete", "secret_delete"),
    ] {
        assert!(
            source.contains(&format!("{call}: \"{command}\"")),
            "{call} is not mapped to {command}"
        );
    }
}
