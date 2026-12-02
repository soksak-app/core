use super::{MAIN_REPLY_COMMANDS, command_names};

// contract: surface-layout.keyboard-follows-the-focus-ring
#[test]
fn the_page_can_move_the_keyboard_through_a_registered_command() {
    assert!(command_names().contains(&"surface_focus"));
}

// contract: surface-layout.keys-wait-for-the-decision
#[test]
fn no_command_holds_the_keys_or_ends_a_hold() {
    assert!(!command_names().contains(&"keyboard_hold"));
    assert!(!command_names().contains(&"keyboard_decided"));
}

// contract: surface-layout.page-cancels-preparation
#[test]
fn the_page_can_cancel_a_preparation_through_a_registered_command() {
    assert!(command_names().contains(&"cancel_surfaces"));
}

// contract: surface-layout.layout-reply-leaves-from-the-main-thread
#[test]
fn the_layout_commands_reply_from_the_main_thread_and_not_from_a_runtime_task() {
    for command in ["sync_surfaces", "present_surfaces"] {
        assert!(MAIN_REPLY_COMMANDS.contains(&command), "{command}");
        assert!(
            !command_names().contains(&command),
            "{command} is registered as a command whose reply leaves from a runtime task"
        );
    }
}
