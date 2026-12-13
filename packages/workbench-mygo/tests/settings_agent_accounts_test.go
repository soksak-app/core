package workbench_test

import (
	"reflect"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The page agents holds the section accounts with one account list for each loaded plugin that declares accounts. The list is headed
// by the plugin name, and its rows are the rows of the account list of the plugin page (docs/spec/settings.md#plugin-page).
func TestTheAgentPageDrawsTheAccountListOfThePluginThatDeclaresAccounts(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	f.settle()

	const status = `{"plugins":[{"plugin":"agents","accounts":[{"id":"work","kind":"claude","provider":null,"key":null,"models":null,"login":true,"source":null,"until":"2026-12-01T09:00:00+09:00","usage":[{"label":"5시간","used":42,"resets":"2026-11-26T15:00:00+09:00"}],"running":false,"error":null}]}]}`
	if got := f.status("core.accounts"); got != status {
		t.Fatalf("core.accounts on the agent page is %s", got)
	}
	rows := f.control("core.settings-tab.account")
	want := []string{"work claude 로그인됨"+localInstant("2026-12-01T09:00:00+09:00")+"까지5시간 42% · "+localInstant("2026-11-26T15:00:00+09:00")+" 초기화로그아웃work 계정 제거"}
	var labels []string
	for _, row := range rows {
		labels = append(labels, row.Label)
	}
	if !reflect.DeepEqual(labels, want) {
		t.Fatalf("the agent page rows are %q, want %q", labels, want)
	}
	// The menu names the plugin too (docs/spec/settings.md#menu), so only the pane counts.
	heads := paneTexts(f, "에이전트")
	if heads != 1 {
		t.Fatalf("the agent page draws the plugin head %d times; the texts are %q", heads, f.tester.Texts())
	}
}

// paneTexts returns the count of the drawn texts of the pane of the settings tab that read label.
func paneTexts(f *shellFixture, label string) int {
	f.t.Helper()
	count := 0
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Label == label && node.FontSize > 0 && len(node.Children) == 0 {
				count++
			}
			walk(node.Children)
		}
	}
	walk(exposedNodeOf(f, "core.settings-tab.pane", "").Children)
	return count
}

// The account row draws its identifier at set-text (12.5 points, the .acct-row of the design) and its CLI at set-text-help (11.5 points,
// the .c-desc of the design), both in the mono font (docs/spec/settings.md#plugin-page).
func TestTheAccountRowDrawsItsIdentifierAtSetTextAndItsCLIAsADescription(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	f.settle()
	if sizes := textSizesOf(f.tester.ElementTree(), "work"); len(sizes) != 1 || sizes[0] != 12.5 {
		t.Errorf("the identifier work of the account row is drawn at %v points, want once at set-text, 12.5", sizes)
	}
	if sizes := textSizesOf(f.tester.ElementTree(), "claude"); len(sizes) != 1 || sizes[0] != 11.5 {
		t.Errorf("the CLI claude of the account row is drawn at %v points, want once at set-text-help, 11.5", sizes)
	}
}
