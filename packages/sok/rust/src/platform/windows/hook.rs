//! The entry of the session restart hook (docs/spec/agent-roles.md#session-restart-hook).

use super::super::HookAgent;

/// The entry that names a shell of Windows for the agent, because a plain Windows has no sh. Claude Code runs the PowerShell line of
/// the member shell; Codex keeps the shell line of the other systems and runs commandWindows through cmd.exe /C. Each line exits 0
/// when SOKSAK_CONFIG_DIR is not set, and otherwise runs the sok of PATH, since the Windows host links no sok into the configuration
/// directory.
pub fn entry(agent: HookAgent, line: &str) -> Vec<(&'static str, String)> {
    match agent {
        HookAgent::Codex => vec![
            ("command", line.to_string()),
            (
                "commandWindows",
                "if defined SOKSAK_CONFIG_DIR sok role identity --soksak-hook".to_string(),
            ),
        ],
        HookAgent::Claude => vec![
            (
                "command",
                "if (-not $env:SOKSAK_CONFIG_DIR) { exit 0 }; sok role identity --soksak-hook"
                    .to_string(),
            ),
            ("shell", "powershell".to_string()),
        ],
    }
}
