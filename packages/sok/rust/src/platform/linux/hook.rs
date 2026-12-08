//! The entry of the session restart hook (docs/spec/agent-roles.md#session-restart-hook).

use super::super::HookAgent;

/// The shell line for each agent: Claude Code and Codex run a command hook through a shell of sh on this system.
pub fn entry(_agent: HookAgent, line: &str) -> Vec<(&'static str, String)> {
    vec![("command", line.to_string())]
}
