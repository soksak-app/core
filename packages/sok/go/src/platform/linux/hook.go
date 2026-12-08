//go:build linux

package linux

import "github.com/soksak-app/core/packages/sok/go/src/platform"

// HookEntry is the shell line for each agent: Claude Code and Codex run a command hook through a shell of sh on this system.
func (linux) HookEntry(_ platform.HookAgent, line string) []platform.HookMember {
	return []platform.HookMember{{Key: "command", Value: line}}
}
