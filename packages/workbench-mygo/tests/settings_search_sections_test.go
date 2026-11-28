package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// A search finds a setting of a core page by the key of the setting, and the result names the label that the page draws
// (docs/spec/settings.md#search).
func TestTheSearchFindsAKeyedSettingByItsKey(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.find", map[string]any{"query": "memorySaverDelay"})
	f.settle()
	if !f.tester.HasText("숨긴 뒤 내리기까지") {
		t.Fatalf("the search for the key memorySaverDelay draws no row 숨긴 뒤 내리기까지; the texts are %q", f.tester.Texts())
	}
}

// Guard: the delay of memory saving is disabled while memorySaver is off, so its slider takes no increment
// (docs/spec/settings.md#dependency-and-validation-rules). The page reads the parent of the row from its declaration.
func TestTheMemoryDelayIsDisabledWhileMemorySaverIsOff(t *testing.T) {
	f := opened(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"memorySaver": false}, "scope": "common"})
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "memorySaverDelay")
	if !ok {
		t.Fatal("no slider memorySaverDelay on the page behavior")
	}
	if node.Actions&ui.ActionIncrement != 0 {
		t.Fatal("the delay takes an increment while memorySaver is off; the row must be disabled")
	}
}
