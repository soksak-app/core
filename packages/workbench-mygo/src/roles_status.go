package workbench

import (
	"encoding/json"
	"fmt"
)

// The role status of each tab (docs/spec/agent-roles.md#tab-role-state): the answer of each role operation of this window
// updates it, and a change of the stored workspace re-reads the watched tabs. The status of a tab without a role is the null
// members.

// noRole is the status of a tab without a role.
func noRole() map[string]any {
	return map[string]any{"role": nil, "generation": nil, "state": nil, "seq": 0, "fingerprint": nil, "path": nil}
}

// roleStatus is the status core.tab.role of tab: the last answer of the host. The first read of a tab starts the read of its stored
// record and holds the null members until the host answers, which the registry then sends to the watches, as rolesDefinitions does.
func (s *Shell) roleStatus(tab string) any {
	s.rolesMu.Lock()
	held, ok := s.roles[tab]
	reading := s.rolesReading[tab]
	if !ok && !reading {
		if s.rolesReading == nil {
			s.rolesReading = map[string]bool{}
		}
		s.rolesReading[tab] = true
	}
	s.rolesMu.Unlock()
	if ok {
		return held
	}
	if !reading {
		s.readRole(tab)
	}
	return noRole()
}

// readRole reads the role status of tab from the host and gives the answer to the watches of the registry.
func (s *Shell) readRole(tab string) {
	s.calls.CallInOrder("role read", "workspace", map[string]any{"kind": "role", "tab": tab}, func(value any, err error) {
		s.rolesMu.Lock()
		delete(s.rolesReading, tab)
		s.rolesMu.Unlock()
		if err != nil {
			s.fail(err)
			return
		}
		s.roleAnswered(tab, value)
	})
}

// roleAnswered keeps the answer of a role operation or read of the host as the status of its tab and sends it to the watches. The
// Go host answers a typed value, so the status holds its JSON value, as the page holds the value of the call.
func (s *Shell) roleAnswered(tab string, value any) {
	data, err := json.Marshal(value)
	if err != nil {
		s.fail(fmt.Errorf("core.tab.role %s: %w", tab, err))
		return
	}
	var held any
	if err := json.Unmarshal(data, &held); err != nil {
		s.fail(fmt.Errorf("core.tab.role %s: %w", tab, err))
		return
	}
	s.rolesMu.Lock()
	if s.roles == nil {
		s.roles = map[string]any{}
	}
	s.roles[tab] = held
	s.rolesMu.Unlock()
	if err := s.registry.Changed(); err != nil {
		s.fail(err)
	}
}

// rolesDefinitions is the status core.roles: the last answer of the host. Before the first answer it holds the empty definitions and
// starts the first read, which the registry sends to the watches when it answers (docs/spec/agent-roles.md#role-status).
func (s *Shell) rolesDefinitions() any {
	s.rolesMu.Lock()
	held := s.rolesStatus
	s.rolesMu.Unlock()
	if held == nil {
		s.refreshRolesStatus()
		return map[string]any{"seq": 0, "roles": []any{}}
	}
	return held
}

// refreshRolesRead re-reads the role definitions after a change of the stored workspace, a role change of any window notifies every
// window (docs/spec/agent-roles.md#role-status). It reads only after the first read of core.roles, so a window that reads no
// role status makes no call for it.
func (s *Shell) refreshRolesRead() {
	s.rolesMu.Lock()
	read := s.rolesStatus != nil
	s.rolesMu.Unlock()
	if read {
		s.refreshRolesStatus()
	}
}

// refreshRolesStatus reads the role definitions of the host and gives the registry the value; the registry sends it only when it
// differs from the last one.
func (s *Shell) refreshRolesStatus() {
	s.calls.CallInOrder("roles status", "workspace", map[string]any{"kind": "rolesStatus"}, func(value any, err error) {
		if err != nil {
			s.fail(err)
			return
		}
		s.rolesMu.Lock()
		s.rolesStatus = value
		s.rolesMu.Unlock()
		if err := s.registry.Changed(); err != nil {
			s.fail(err)
		}
	})
}

// refreshRoles re-reads the role status of each watched tab after a change of the stored workspace, because a role change of
// any window notifies it, and gives each answer to the watches of the registry.
func (s *Shell) refreshRoles() {
	for _, tab := range s.registry.WatchedSurfaces("core.tab.role") {
		s.calls.CallInOrder("role read", "workspace", map[string]any{"kind": "role", "tab": tab}, func(value any, err error) {
			if err != nil {
				s.fail(err)
				return
			}
			s.roleAnswered(tab, value)
		})
	}
}
