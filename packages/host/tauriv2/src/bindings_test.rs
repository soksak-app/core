use super::{MAIN_REPLY_COMMANDS, SURFACE_COMMANDS, command_names};

// Each command that a surface webview is served is a command of the registration, either one of the table or one that
// `main_reply` runs, so the page wire of a surface names no command that the handler cannot run.
// contract: tauriv2.bindings.surface-commands-are-registered
#[test]
fn each_command_served_to_a_surface_is_a_registered_command() {
    for command in SURFACE_COMMANDS {
        assert!(
            command_names().contains(command) || MAIN_REPLY_COMMANDS.contains(command),
            "{command} is served to a surface but is not registered"
        );
    }
}
