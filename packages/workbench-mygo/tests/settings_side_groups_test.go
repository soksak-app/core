package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// sideGroupPage opens the page of the plugin acme, which holds the window and card sidebar groups (docs/spec/settings.md#plugin-page).
func sideGroupPage(t *testing.T) *shellFixture {
	t.Helper()
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:acme")
	return f
}

// textNodeOf returns the element whose text is the text, or false when no element has it.
func textNodeOf(nodes []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Text == text && len(node.Children) == 0 {
			return node, true
		}
		if found, ok := textNodeOf(node.Children, text); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// labelNodeOf returns the element with the label, or false when no element has it.
func labelNodeOf(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Label == label {
			return node, true
		}
		if found, ok := labelNodeOf(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// textLeavesOf counts the text elements that have no child and the text.
func textLeavesOf(nodes []ui.ElementNode, text string) int {
	count := 0
	for _, node := range nodes {
		if node.Text == text && len(node.Children) == 0 {
			count++
		}
		count += textLeavesOf(node.Children, text)
	}
	return count
}

// containsTextOf says whether an element below the node has the text.
func containsTextOf(node ui.ElementNode, text string) bool {
	for _, child := range node.Children {
		if child.Text == text || containsTextOf(child, text) {
			return true
		}
	}
	return false
}

// The title of a sidebar group is drawn at 12 points, the title size of the declared chrome, with the line height of the chrome metrics
// (docs/spec/settings.md#plugin-page). Its box is as wide as its column, so its height carries the size.
func TestTheSideGroupTitleIsTwelvePointsHigh(t *testing.T) {
	f := sideGroupPage(t)
	title, ok := textNodeOf(f.tester.ElementTree(), "창 사이드바")
	if !ok {
		t.Fatalf("the page has no title 창 사이드바, texts %q", f.tester.Texts())
	}
	if want := float32(12 * 1.45); !designNear(title.Bounds.H, want) {
		t.Fatalf("the title is %v high, want %v for 12 points", title.Bounds.H, want)
	}
}

// The focus note shows in the row of a window side that the workspace hides while the plugin links a set to it (docs/spec/settings.md#plugin-page).
func TestTheFocusNoteShowsForAHiddenWindowSideWithALinkedSet(t *testing.T) {
	f := opened(t)
	f.run("core.settings.change", map[string]any{"key": "right", "value": false, "scope": "common"})
	f.run("core.settings.link", map[string]any{"place": "window-right", "plugin": "acme", "set": "set-1", "scope": "common"})
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:acme")
	notes := 0
	for _, text := range f.tester.Texts() {
		if text == "포커스 동안만 보임" {
			notes++
		}
	}
	if notes != 1 {
		t.Fatalf("the page shows %d focus notes, want one for the hidden right side, texts %q", notes, f.tester.Texts())
	}
}

// The rows of a sidebar group sit in one card under its title and description (docs/spec/settings.md#plugin-page).
func TestTheSideGroupRowsSitInOneCard(t *testing.T) {
	f := sideGroupPage(t)
	group, ok := labelNodeOf(f.tester.ElementTree(), "창 사이드바")
	if !ok {
		t.Fatalf("the page has no window sidebar group, texts %q", f.tester.Texts())
	}
	card, ok := labelNodeOf(group.Children, "창 사이드바 카드")
	if !ok {
		t.Fatal("the window sidebar group holds no card of its rows")
	}
	if !containsTextOf(card, "오른쪽") {
		t.Fatal("the card of the window sidebar group does not hold its rows")
	}
	if titles := textLeavesOf(f.tester.ElementTree(), "창 사이드바"); titles != 1 {
		t.Fatalf("the title 창 사이드바 is drawn as %d text elements, want the group title alone", titles)
	}
}
