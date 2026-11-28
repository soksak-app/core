package workbench_test

import (
	"encoding/json"
	"testing"
)

// The section component draws the title of a group at 12 points and its description at 11.5 points, two points below the
// title (docs/spec/settings.md#declarations). The description of the account group is one line at the 600-point width of
// .c-grp-d, so its height is the title height scaled by 11.5 / 12.
func TestTheSectionDescriptionIsOneLineElevenPointFiveHigh(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{{"id": "account-1", "name": "업무", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	f.settle()
	tree := f.tester.ElementTree()
	title, ok := textNodeOf(tree, "계정")
	if !ok {
		t.Fatalf("the plugin page has no group title 계정, texts %q", f.tester.Texts())
	}
	help, ok := textNodeOf(tree, "에이전트 CLI 계정.")
	if !ok {
		t.Fatalf("the plugin page has no group description, texts %q", f.tester.Texts())
	}
	if want := title.Bounds.H * 11.5 / 12; !designNear(help.Bounds.H, want) {
		t.Fatalf("the group description is %v high, want %v for 11.5 points", help.Bounds.H, want)
	}
	if gap := help.Bounds.Y - (title.Bounds.Y + title.Bounds.H); !designNear(gap, 2) {
		t.Fatalf("the description starts %v below the title, want 2", gap)
	}
}
