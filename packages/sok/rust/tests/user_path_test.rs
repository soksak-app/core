//! Checks the user PATH registration of the login shell (docs/spec/cli.md#user-path-registration) in a disposable home with the
//! built sok in an application bundle folder. The platform gives the folder of the setup record, which the platform tests check.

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

use std::path::{Path, PathBuf};

use serde_json::Value;

use agents::{Machine, path_of};
use soksak_sok::setup::{Environment, State, configure_user_path, user_path_state};

/// Whether the platform registers the user PATH; where it does not, the test ends with its reason.
fn user_path_runs() -> bool {
    let platform = soksak_sok::platform::current().expect("current platform");
    match platform.user_path() {
        Ok(()) => true,
        Err(reason) => {
            eprintln!("skipped: {reason}");
            false
        }
    }
}

/// The setup record of the user PATH registration in the user configuration folder that the platform gives for the environment.
fn record(machine: &Machine, environment: &Environment) -> PathBuf {
    soksak_sok::platform::current()
        .expect("platform")
        .user_config_folder(&machine.home, &environment.variables)
        .expect("user configuration folder")
        .join("app.soksak/agent-setup.json")
}

// contract: cli.setup.user-path-registration
#[test]
fn user_path_is_installed_once_and_stays_disabled_after_removal() {
    if !user_path_runs() {
        return;
    }
    let machine = Machine::new("user-path");
    let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
    let profile = machine.home.join(".zshrc");
    let original = b"# settings owned by the person\n";
    std::fs::write(&profile, original).expect("write startup file");
    let public = machine.home.join(".local/bin/sok");
    let private = machine.home.join(".local/share/soksak/sok");
    let mut environment = Environment {
        home: Some(machine.home_text()),
        path: Some("/usr/bin:/bin".to_string()),
        claude_config_dir: None,
        variables: Default::default(),
    };
    let settings = record(&machine, &environment);
    let initial = user_path_state(&environment).expect("inspect missing registration");
    assert_eq!(
        (initial.enabled, initial.state),
        (Some(true), State::Missing)
    );
    assert!(!settings.exists());
    assert!(configure_user_path(&environment, "/bin/zsh", &sok, None).expect("register"));
    assert_eq!(std::fs::read_link(&public).expect("public link"), private);
    assert_eq!(std::fs::read_link(&private).expect("private link"), sok);
    let installed = std::fs::read_to_string(&profile).expect("read installed startup file");
    assert!(installed.starts_with(std::str::from_utf8(original).expect("startup text")));
    assert_eq!(installed.matches("# >>> soksak PATH >>>").count(), 1);
    let preferences: Value = serde_json::from_slice(&std::fs::read(&settings).expect("settings"))
        .expect("parse preferences");
    assert_eq!(
        preferences,
        serde_json::json!({
            "format": 1,
            "path": {"enabled": true, "profiles": [profile]}
        })
    );
    environment.path = Some(path_of(&[
        Path::new("/usr/bin"),
        Path::new("/bin"),
        &machine.home.join(".local/bin"),
    ]));
    let active = user_path_state(&environment).expect("inspect registered path");
    assert_eq!((active.enabled, active.state), (Some(true), State::Ok));
    assert!(!configure_user_path(&environment, "/bin/zsh", &sok, None).expect("reconcile again"));
    assert_eq!(
        std::fs::read_to_string(&profile).expect("same startup file"),
        installed
    );

    assert!(
        configure_user_path(&environment, "/bin/zsh", &sok, Some(false))
            .expect("disable registration")
    );
    assert!(std::fs::symlink_metadata(&public).is_err());
    assert!(std::fs::symlink_metadata(&private).is_err());
    assert_eq!(
        std::fs::read(&profile).expect("read restored startup file"),
        original
    );
    let disabled = user_path_state(&environment).expect("read disabled preference");
    assert_eq!((disabled.enabled, disabled.state), (Some(false), State::Ok));
    assert!(
        !configure_user_path(&environment, "/bin/zsh", &sok, None).expect("start when disabled")
    );
    assert!(std::fs::symlink_metadata(&public).is_err());
}

// contract: cli.setup.user-path-registration
#[test]
fn existing_links_are_kept_when_user_path_registration_is_disabled() {
    if !user_path_runs() {
        return;
    }
    let machine = Machine::new("existing-user-path");
    let existing = machine.sok_in(
        &machine
            .home
            .join("Applications/Existing.app/Contents/MacOS"),
    );
    let running = machine.sok_in(&machine.home.join("Applications/Running.app/Contents/MacOS"));
    let bin = machine.folder(".local/bin");
    let public = bin.join("sok");
    crate::system::symlink(&existing, &public).expect("existing link");
    let environment = Environment {
        home: Some(machine.home_text()),
        path: Some(path_of(&[&bin])),
        claude_config_dir: None,
        variables: Default::default(),
    };
    let found = user_path_state(&environment).expect("determine current command");
    assert_eq!((found.enabled, found.state), (Some(true), State::Ok));
    assert_eq!(Path::new(&found.file), existing);
    assert!(
        !configure_user_path(&environment, "/bin/zsh", &running, None)
            .expect("keep current command")
    );
    assert!(
        configure_user_path(&environment, "/bin/zsh", &running, Some(false)).expect("set disabled")
    );
    assert_eq!(
        std::fs::read_link(&public).expect("link is unchanged"),
        existing
    );
    assert!(!machine.home.join(".local/share/soksak/sok").exists());
    assert!(!machine.home.join(".zshrc").exists());
}

/// A login shell, the startup files of the home before the registration, and the files that the registration edits.
struct ShellCase {
    shell: &'static str,
    existing: &'static [&'static str],
    xdg: bool,
    edited: &'static [&'static str],
}

// contract: cli.setup.user-path-registration
#[test]
fn user_path_edits_the_startup_files_of_the_login_shell() {
    if !user_path_runs() {
        return;
    }
    let cases = [
        ShellCase {
            shell: "/bin/bash",
            existing: &[],
            xdg: false,
            edited: &[".bash_profile", ".bashrc"],
        },
        ShellCase {
            shell: "/bin/bash",
            existing: &[".profile"],
            xdg: false,
            edited: &[".profile", ".bashrc"],
        },
        ShellCase {
            shell: "/bin/sh",
            existing: &[],
            xdg: false,
            edited: &[".profile"],
        },
        ShellCase {
            shell: "/usr/bin/ksh",
            existing: &[".profile"],
            xdg: false,
            edited: &[".profile"],
        },
        ShellCase {
            shell: "/usr/bin/fish",
            existing: &[],
            xdg: true,
            edited: &["xdg/fish/conf.d/soksak-path.fish"],
        },
    ];
    let original = "# settings owned by the person\n";
    for case in cases {
        let machine = Machine::new("user-path-shell");
        let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
        for name in case.existing {
            std::fs::write(machine.home.join(name), original).expect("write startup file");
        }
        let mut environment = Environment {
            home: Some(machine.home_text()),
            path: Some("/usr/bin:/bin".to_string()),
            claude_config_dir: None,
            variables: Default::default(),
        };
        if case.xdg {
            environment.variables.insert(
                "XDG_CONFIG_HOME".into(),
                machine.home.join("xdg").display().to_string(),
            );
        }
        assert!(
            configure_user_path(&environment, case.shell, &sok, None).expect("register"),
            "{}",
            case.shell
        );
        let edited: Vec<PathBuf> = case
            .edited
            .iter()
            .map(|name| machine.home.join(name))
            .collect();
        for file in &edited {
            let text = std::fs::read_to_string(file)
                .unwrap_or_else(|error| panic!("{} {}: {error}", case.shell, file.display()));
            assert_eq!(
                text.matches("# >>> soksak PATH >>>").count(),
                1,
                "{} {}: {text}",
                case.shell,
                file.display()
            );
        }
        let preferences: Value = serde_json::from_slice(
            &std::fs::read(record(&machine, &environment)).expect("settings"),
        )
        .expect("parse preferences");
        assert_eq!(
            preferences["path"]["profiles"],
            serde_json::json!(edited),
            "{}",
            case.shell
        );
        assert!(
            configure_user_path(&environment, case.shell, &sok, Some(false)).expect("disable"),
            "{}",
            case.shell
        );
        for (name, file) in case.edited.iter().zip(&edited) {
            if case.existing.contains(name) {
                assert_eq!(
                    std::fs::read_to_string(file).expect("restored startup file"),
                    original,
                    "{}",
                    case.shell
                );
            } else {
                assert!(
                    std::fs::symlink_metadata(file).is_err(),
                    "{} {} remains",
                    case.shell,
                    file.display()
                );
            }
        }
    }
    let machine = Machine::new("user-path-csh");
    let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
    let environment = Environment {
        home: Some(machine.home_text()),
        path: Some("/usr/bin:/bin".to_string()),
        claude_config_dir: None,
        variables: Default::default(),
    };
    assert_eq!(
        configure_user_path(&environment, "/bin/tcsh", &sok, None),
        Err("the login shell /bin/tcsh does not support soksak PATH registration".to_string())
    );
}

// contract: cli.setup.user-path-registration
#[test]
fn user_path_registration_refuses_a_home_of_another_user() {
    if !user_path_runs() {
        return;
    }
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
