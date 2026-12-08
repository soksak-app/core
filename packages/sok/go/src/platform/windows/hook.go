//go:build windows

package windows

import "github.com/soksak-app/core/packages/sok/go/src/platform"

// HookEntry is the entry that names a shell of Windows for the agent (docs/spec/agent-roles.md#session-restart-hook), because a
// plain Windows has no sh. Claude Code runs the PowerShell line of the member shell; Codex keeps the shell line of the other systems
// and runs commandWindows through cmd.exe /C. Each line exits 0 when SOKSAK_CONFIG_DIR is not set, and otherwise runs the sok of
// PATH, since the Windows host links no sok into the configuration directory.
func (windows) HookEntry(agent platform.HookAgent, line string) []platform.HookMember {
	if agent == platform.HookCodex {
		return []platform.HookMember{
			{Key: "command", Value: line},
			{Key: "commandWindows", Value: "if defined SOKSAK_CONFIG_DIR sok role identity --soksak-hook"},
		}
	}
	return []platform.HookMember{
		{Key: "command", Value: "if (-not $env:SOKSAK_CONFIG_DIR) { exit 0 }; sok role identity --soksak-hook"},
		{Key: "shell", Value: "powershell"},
	}
}
