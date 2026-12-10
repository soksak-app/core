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
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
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
	// Each box holds its gap below the text as its padding (sectionTextGaps), so the lines are the box less that gap.
	titleGap, descriptionGap := sectionTextGaps(t)
	if want := (title.Bounds.H - titleGap) * 11.5 / 12; !designNear(help.Bounds.H-descriptionGap, want) {
		t.Fatalf("the group description is %v high above its gap, want %v for 11.5 points", help.Bounds.H-descriptionGap, want)
	}
	if gap := help.Bounds.Y - (title.Bounds.Y + title.Bounds.H - titleGap); !designNear(gap, 2) {
		t.Fatalf("the description starts %v below the title, want 2", gap)
	}
}
