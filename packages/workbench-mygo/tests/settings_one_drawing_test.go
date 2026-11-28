package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// countExposedWithItem counts the elements of the tree that carry the element name with the item.
func countExposedWithItem(nodes []ui.ElementNode, name, item string) int {
	count := 0
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name && exposed.Item == item {
			count++
		}
		count += countExposedWithItem(node.Children, name, item)
	}
	return count
}

// TestAPluginRowIsDrawnOnceWithItsPluginElement checks that the mygo host draws the row of a plugin of Installed once, as the element
// core.settings-tab.plugin-row with the plugin id as its item (docs/spec/settings.md#plugins).
func TestAPluginRowIsDrawnOnceWithItsPluginElement(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	if n := countExposedWithItem(f.tester.ElementTree(), "core.settings-tab.plugin-row", "card"); n != 1 {
		t.Fatalf("the row of the plugin card is drawn %d times, want 1", n)
	}
}

// TestTheEditedSetIsDrawnOnceWithItsSetListAndSetEditorElements checks that the mygo host draws the set row and the editor of the edited
// set once each: the set card with the set id as its item, the name control and the layout segments with the set key, which the
// editor carries and the spec gives no element of its own (docs/spec/settings.md#sidebar-sets, #set-editor).
func TestTheEditedSetIsDrawnOnceWithItsSetListAndSetEditorElements(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	tree := f.tester.ElementTree()
	if n := countExposedWithItem(tree, "core.settings-tab.set-card", "set-2"); n != 1 {
		t.Fatalf("the card of the edited set is drawn %d times, want 1", n)
	}
	if n := countExposedWithItem(tree, "core.settings-tab.set-title", "title:set-2"); n != 1 {
		t.Fatalf("the name control of the editor is drawn %d times, want 1", n)
	}
	// The Segmented of the layout draws one element per value, each with the key of the set and the value as its item.
	for _, value := range []string{"list", "tabs"} {
		if n := countExposedWithItem(tree, "core.settings-tab.layout", "layout:set-2:"+value); n != 1 {
			t.Fatalf("the layout segment %s of the editor is drawn %d times, want 1", value, n)
		}
	}
}
