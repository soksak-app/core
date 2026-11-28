package workbench_test

import (
	"encoding/json"
	"reflect"
	"testing"
)

// The AccountList of the agents page draws each account as its identifier and CLI line, a badge with its login state, the expiry
// as its own line, the usage lines and the buttons, and the new account row disables core.settings-tab.account-add while its name is empty
// (docs/spec/settings.md#plugin-page).
func TestTheAccountListDrawsTheBadgeAndTheExpiryLineOfEachAccount(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}, {stdout: loggedOut}, {stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{
		{"id": "account-1", "name": "업무", "kind": "claude"},
		{"id": "account-2", "name": "개인", "kind": "codex"},
		{"id": "account-3", "name": "외부", "kind": "claude"},
	})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	f.settle()

	var rows, badges []string
	for _, control := range f.modal().Controls {
		switch control.Name {
		case "core.settings-tab.account":
			rows = append(rows, control.Label)
		case "core.settings-tab.account-state":
			badges = append(badges, control.Label)
		}
	}
	wantRows := []string{
		"개인 codex 로그인 안 됨로그인이름 변경개인 계정 제거",
		"업무 claude 로그인됨2026-12-01T09:00:00+09:00까지5시간 42% · 2026-11-26T15:00:00+09:00 초기화로그아웃이름 변경업무 계정 제거",
		"외부 claude 로그인 안 됨로그인이름 변경외부 계정 제거",
	}
	if !reflect.DeepEqual(rows, wantRows) {
		t.Fatalf("the rows are %q, want %q", rows, wantRows)
	}
	if wantBadges := []string{"로그인 안 됨", "로그인됨", "로그인 안 됨"}; !reflect.DeepEqual(badges, wantBadges) {
		t.Fatalf("the badges are %q, want %q", badges, wantBadges)
	}
	if add := f.control("core.settings-tab.account-add"); len(add) != 1 || !addDisabled(f) {
		t.Fatalf("the add button with an empty name is not disabled: %+v", add)
	}
	f.run("core.settings-tab.account-name", map[string]any{"plugin": "agents", "name": "새 업무"})
	if addDisabled(f) {
		t.Fatal("the add button stays disabled after a name is typed")
	}
}

// addDisabled tells whether the control core.settings-tab.account-add of the new account row is disabled.
func addDisabled(f *shellFixture) bool {
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.account-add" {
			return control.Disabled
		}
	}
	f.t.Fatal("the new account row has no add button")
	return false
}
