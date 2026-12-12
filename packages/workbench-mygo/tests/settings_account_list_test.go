package workbench_test

import (
	"encoding/json"
	"reflect"
	"testing"
)

// The AccountList of the agents page draws each account as its identifier and CLI line, a badge with its login state, the expiry
// as its own line, the usage lines and the buttons, and the new account row disables core.settings-tab.account-add while its identifier is empty
// (docs/spec/settings.md#plugin-page).
func TestTheAccountListDrawsTheBadgeAndTheExpiryLineOfEachAccount(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}, {stdout: loggedOut}, {stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{
		{"id": "work", "kind": "claude"},
		{"id": "personal", "kind": "codex"},
		{"id": "external", "kind": "claude"},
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
		"work claude 로그인됨"+localInstant("2026-12-01T09:00:00+09:00")+"까지5시간 42% · "+localInstant("2026-11-26T15:00:00+09:00")+" 초기화로그아웃work 계정 제거",
		"personal codex 로그인 안 됨로그인personal 계정 제거",
		"external claude 로그인 안 됨로그인external 계정 제거",
	}
	if !reflect.DeepEqual(rows, wantRows) {
		t.Fatalf("the rows are %q, want %q", rows, wantRows)
	}
	if wantBadges := []string{"로그인됨", "로그인 안 됨", "로그인 안 됨"}; !reflect.DeepEqual(badges, wantBadges) {
		t.Fatalf("the badges are %q, want %q", badges, wantBadges)
	}
	if add := f.control("core.settings-tab.account-add"); len(add) != 1 || !addDisabled(f) {
		t.Fatalf("the add button with an empty identifier is not disabled: %+v", add)
	}
	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "new_1"})
	if addDisabled(f) {
		t.Fatal("the add button stays disabled after a valid identifier is typed")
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

// The source caption of a logged-in account is the element core.settings-tab.account-source of its row, with the text of the source
// (docs/spec/settings.md#plugin-page).
func TestTheSourceOfALoginIsTheElementOfItsRow(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: `{"login":true,"source":"환경 인증","until":null,"usage":[]}`}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	f.settle()

	var sources []string
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.account-source" {
			sources = append(sources, control.Label)
		}
	}
	if want := []string{"환경 인증"}; !reflect.DeepEqual(sources, want) {
		t.Fatalf("the source elements are %q, want %q", sources, want)
	}
}
