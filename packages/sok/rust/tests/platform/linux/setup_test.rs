//! Checks the setup operations of sok that Linux decides (docs/spec/cli.md#user-path-registration): the setup record of the user
//! PATH registration is in the user configuration folder of the XDG Base Directory Specification of the login shell.

#![cfg(target_os = "linux")]

#[path = "../../support/agents.rs"]
mod agents;
#[path = "../../support/folder.rs"]
mod folder;
#[path = "../../support/signal_end.rs"]
mod signal_end;

use std::os::unix::fs::PermissionsExt;

use agents::Machine;
use soksak_sok::setup::{Environment, configure_user_path};

// contract: cli.setup.user-path-registration
#[test]
fn the_setup_record_is_in_the_xdg_configuration_folder() {
    // Each case is the XDG_CONFIG_HOME of the login shell, absolute when it names a folder of the home, and the folder of the home
    // that holds the record.
    for (xdg, absolute, folder) in [
        (None, false, ".config"),
        (Some("relative"), false, ".config"),
        (Some("xdg"), true, "xdg"),
    ] {
        let machine = Machine::new("user-path-record");
        let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
        let mut environment = Environment {
            home: Some(machine.home_text()),
            path: Some("/usr/bin:/bin".to_string()),
            claude_config_dir: None,
            variables: Default::default(),
        };
        if let Some(xdg) = xdg {
            let value = if absolute {
                machine.home.join(xdg).display().to_string()
            } else {
                xdg.to_string()
            };
            environment
                .variables
                .insert("XDG_CONFIG_HOME".to_string(), value);
        }
        assert!(
            configure_user_path(&environment, "/bin/zsh", &sok, None).expect("register"),
            "XDG_CONFIG_HOME {xdg:?}"
        );
        let record = machine
            .home
            .join(folder)
            .join("app.soksak/agent-setup.json");
        let mode = std::fs::metadata(&record)
            .unwrap_or_else(|error| {
                panic!("XDG_CONFIG_HOME {xdg:?}: {}: {error}", record.display())
            })
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{}", record.display());
        assert!(
            !machine.home.join("Library").exists(),
            "XDG_CONFIG_HOME {xdg:?}: a Library folder was created"
        );
    }
}
