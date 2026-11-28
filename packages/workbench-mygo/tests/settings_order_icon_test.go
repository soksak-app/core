package workbench_test

import (
	"slices"
	"testing"
)

// The ↑ and ↓ buttons of an order list are icon buttons with the design icons, not text glyphs, as in the web host
// (docs/spec/settings.md#order-rows).
func TestTheOrderButtonsDrawTheDesignIconsNotGlyphs(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	texts := f.tester.Texts()
	if slices.Contains(texts, "↑") || slices.Contains(texts, "↓") {
		t.Fatalf("the order buttons draw text glyphs, want the design icons: %q", texts)
	}
	if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.order", "order:sidebarOrder:1:up"); !ok {
		t.Fatal("no up button of the second row")
	}
}
