//! The core commands that the window runs: each one is a declared core command named once, and each declared command outside them
//! answers as unregistered ([methods](../../../docs/spec/exposure.md#methods)).

use std::collections::HashSet;

use soksak_workbench_gpuikit::{
    commands::{
        Checked, HOST_RUN, ModelCommand, NOT_RUN, Runner, ShellCommand, names, runner, unregistered,
    },
    declarations::declarations,
};

#[test]
fn each_command_that_the_window_runs_is_a_declared_core_command_named_once() {
    let declared: HashSet<&str> = declarations()
        .entries("commands")
        .iter()
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    let mut seen = HashSet::new();
    for name in names() {
        assert!(declared.contains(name), "{name} is not declared");
        assert!(seen.insert(name), "{name} is named twice");
        assert!(runner(name).is_some(), "{name} has no runner");
    }
}

/// Each declared core command is run by the window, registered by each surface document, run by the host, or listed as a command
/// that the window does not run yet, and a listed command is no command that the window runs.
#[test]
fn each_declared_command_is_run_by_the_window_or_listed() {
    let documents: HashSet<&str> = declarations()
        .surface_document("commands")
        .iter()
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    for entry in declarations().entries("commands") {
        let name = entry["name"].as_str().expect("a command name");
        let listed = HOST_RUN.contains(&name) || NOT_RUN.contains(&name);
        assert!(
            runner(name).is_some() || documents.contains(name) || listed,
            "the declared command {name} is neither run by the window nor listed"
        );
        assert!(
            !(listed && runner(name).is_some()),
            "{name} is listed and run by the window"
        );
    }
}

#[test]
fn a_command_resolves_to_the_part_that_runs_it_and_another_is_unregistered() {
    assert_eq!(
        runner("core.settings.secret.read"),
        Some(Runner::Shell(ShellCommand::SecretRead))
    );
    assert_eq!(
        runner("core.tab.select"),
        Some(Runner::Checked(Checked::Model(ModelCommand::TabSelect)))
    );
    assert_eq!(
        runner("core.card.focus"),
        Some(Runner::Checked(Checked::Card))
    );
    assert_eq!(runner("core.accounts.add"), Some(Runner::Account));
    assert_eq!(ModelCommand::TabSelect.name(), "core.tab.select");
    assert_eq!(runner("core.window.new"), None);
    assert_eq!(
        unregistered("core.window.new"),
        "command core.window.new is not registered"
    );
}
