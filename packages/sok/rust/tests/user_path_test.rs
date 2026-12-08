//! Checks the refusal of the user PATH registration for a home of another user (docs/spec/cli.md#user-path-registration) on
//! every system; the registrations themselves are checked by the platform tests.

#[path = "support/platform/system.rs"]
mod system;

#[path = "support/agents.rs"]
mod agents;
#[path = "support/folder.rs"]
mod folder;
#[path = "support/platform/foreign_owner.rs"]
mod foreign_owner;
#[path = "support/signal_end.rs"]
mod signal_end;

use agents::Machine;
use soksak_sok::setup::{Environment, configure_user_path};

// contract: cli.setup.user-path-refuses-a-home-of-another-user
#[test]
fn user_path_registration_refuses_a_home_of_another_user() {
    let machine = Machine::new("user-path-foreign-home");
    let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
    let home = foreign_owner::foreign_owner_directory(&machine.home);
    let environment = Environment {
        home: Some(home.display().to_string()),
        path: Some("/usr/bin:/bin".to_string()),
        claude_config_dir: None,
        variables: Default::default(),
    };
    assert_eq!(
        configure_user_path(&environment, "/bin/zsh", &sok, None),
        Err(format!(
            "{}: the home belongs to another user than this process",
            home.display()
        ))
    );
    let local = home.join(".local");
    assert!(
        std::fs::symlink_metadata(&local).is_err(),
        "the refused registration created {}",
        local.display()
    );
}
