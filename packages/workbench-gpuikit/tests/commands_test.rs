//! The core commands that the window runs: each one is a declared core command named once, and each declared command outside them
//! answers as unregistered ([methods](../../../docs/spec/exposure.md#methods)).

use std::collections::HashSet;

use soksak_workbench_gpuikit::{
    commands::{Checked, ModelCommand, Runner, ShellCommand, names, runner, unregistered},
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
