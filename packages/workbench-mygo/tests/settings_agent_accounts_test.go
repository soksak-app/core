package workbench_test

import (
	"reflect"
	"testing"
)

// The page agents holds the section accounts with one account list for each loaded plugin that declares accounts. The list is headed
// by the plugin name, and its rows are the rows of the account list of the plugin page (docs/spec/settings.md#plugin-page).
func TestTheAgentPageDrawsTheAccountListOfThePluginThatDeclaresAccounts(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}
	f := accountsShell(t, host, []map[string]any{{"id": "account-1", "name": "업무", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	f.settle()

	const status = `{"plugins":[{"plugin":"agents","accounts":[{"id":"account-1","name":"업무","kind":"claude","login":true,"source":null,"until":"2026-12-01T09:00:00+09:00","usage":[{"label":"5시간","used":42,"resets":"2026-11-26T15:00:00+09:00"}],"running":false,"error":null}]}]}`
	if got := f.status("core.accounts"); got != status {
		t.Fatalf("core.accounts on the agent page is %s", got)
	}
	rows := f.control("core.settings-tab.account")
	want := []string{"업무 claude 로그인됨2026-12-01T09:00:00+09:00까지5시간 42% · 2026-11-26T15:00:00+09:00 초기화로그아웃이름 변경업무 계정 제거"}
	var labels []string
	for _, row := range rows {
		labels = append(labels, row.Label)
	}
	if !reflect.DeepEqual(labels, want) {
		t.Fatalf("the agent page rows are %q, want %q", labels, want)
	}
	heads := 0
	for _, text := range f.tester.Texts() {
		if text == "에이전트" {
			heads++
		}
	}
	if heads != 1 {
		t.Fatalf("the agent page draws the plugin head %d times; the texts are %q", heads, f.tester.Texts())
	}
}
