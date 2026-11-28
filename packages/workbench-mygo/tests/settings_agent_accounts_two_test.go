package workbench_test

import (
	"reflect"
	"strings"
	"testing"
)

// accountsDocumentTwo declares the plugin agents and a second plugin tools that also declares accounts, so the page 에이전트 연동 shows one
// account list for each of them.
var accountsDocumentTwo = strings.TrimSuffix(accountsDocument, "]}") + `,
	{"id":"tools","package":"tools","version":"1.0.0","folder": "/installed/tools", "manifest":{"maker":"acme","id":"tools","name":"도구","description":"도구 정의.",
		"sections":[{"id":"tools.list","name":"목록","composition":{"kind":"view","page":"l.html"},"height":"fill"}],
		"programs":{"account-status":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-login":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-logout":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]}},
		"data":{"accounts":{"schema":{"type":"array"},"default":[],"scope":"plugin"}},
		"accounts":{"kinds":[{"value":"claude","label":"Claude Code"},{"value":"codex","label":"Codex"}],
			"programs":{"status":"account-status","login":"account-login","logout":"account-logout"}}}}]}`

// twoAccountsShell is a shell whose installed plugins are accountsDocumentTwo, with the records of each plugin.
func twoAccountsShell(t *testing.T, host *accountsHost, records map[string][]map[string]any) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = accountsDocumentTwo
	stored.extra = host.calls()
	stored.pluginData = map[string]map[string]any{}
	for plugin, list := range records {
		stored.pluginData[plugin] = map[string]any{"accounts": map[string]any{"format": 1, "value": list}}
	}
	return newShell(t, stored)
}

// The page 에이전트 연동 holds one account list for each loaded plugin that declares accounts. Each list keeps its own draft of the new
// account and of the account in edit, and each add command takes the plugin of its list (docs/spec/settings.md#plugin-page).
func TestTheAgentPageKeepsOneDraftForEachAccountList(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}, {stdout: loggedOut}}}
	f := twoAccountsShell(t, host, map[string][]map[string]any{
		"agents": {{"id": "account-1", "name": "업무", "kind": "claude"}},
		"tools":  {{"id": "account-2", "name": "도구계정", "kind": "codex"}},
	})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	f.settle()

	var rows []string
	for _, row := range f.control("core.settings-tab.account") {
		rows = append(rows, row.Label)
	}
	wantRows := []string{
		"업무 claude 로그인 안 됨로그인이름 변경업무 계정 제거",
		"도구계정 codex 로그인 안 됨로그인이름 변경도구계정 계정 제거",
	}
	if !reflect.DeepEqual(rows, wantRows) {
		t.Fatalf("the agent page rows are %q, want %q", rows, wantRows)
	}
	heads := map[string]int{}
	for _, text := range f.tester.Texts() {
		if text == "에이전트" || text == "도구" {
			heads[text]++
		}
	}
	if heads["에이전트"] != 1 || heads["도구"] != 1 {
		t.Fatalf("the list heads are drawn %v; the texts are %q", heads, f.tester.Texts())
	}

	f.run("core.settings-tab.account-name", map[string]any{"plugin": "agents", "name": "새 업무"})
	f.run("core.settings-tab.account-name", map[string]any{"plugin": "tools", "name": "다른"})
	f.run("core.settings-tab.account-kind", map[string]any{"plugin": "agents", "kind": "codex"})

	var names []string
	for _, field := range f.control("core.settings-tab.account-name") {
		names = append(names, *field.Value)
	}
	if want := []string{"새 업무", "다른"}; !reflect.DeepEqual(names, want) {
		t.Fatalf("the new account names are %q, want %q", names, want)
	}
	var adds []map[string]any
	for _, add := range f.control("core.settings-tab.account-add") {
		adds = append(adds, add.Command.Params)
	}
	wantAdds := []map[string]any{
		{"plugin": "agents", "name": "새 업무", "kind": "codex"},
		{"plugin": "tools", "name": "다른", "kind": "claude"},
	}
	if !reflect.DeepEqual(adds, wantAdds) {
		t.Fatalf("the add commands are %v, want %v", adds, wantAdds)
	}
	status := f.status("core.accounts")
	if strings.Index(status, `"plugin":"agents"`) < 0 || strings.Index(status, `"plugin":"agents"`) > strings.Index(status, `"plugin":"tools"`) {
		t.Fatalf("core.accounts %s does not hold agents before tools", status)
	}
}
