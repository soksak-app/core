package workbench_test

import "testing"

// An item of the menu is settingsMenuItem of docs/spec/components/settings.json: the shown page stays on acc-soft under the pointer, as
// the design draws .c-nav-i.on after .c-nav-i:hover, and the dot of an enabled plugin stands at the end of its item inside the padding
// u-4 (docs/spec/settings.md#menu, F1987-7.38).
func TestTheMenuItemIsSettingsMenuItem(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	// The fixture has two terminal plugins and no choice, so the shell asks for the choice with its error record
	// (docs/spec/plugins.md#plugin-categories); the test expects that record and no other.
	f.declared = append(f.declared, shownRecord{"workbench", "card.terminal: choose a terminal plugin"})
	f.clickQuiet("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	item := f.box("core.settings-tab.nav", "nav:look")
	before := f.pixelOf(item.X+3, item.Y+item.H/2)
	f.tester.Move(item.X+item.W/2, item.Y+item.H/2)
	f.settle()
	if got := f.pixelOf(item.X+3, item.Y+item.H/2); !near(got, before) {
		t.Errorf("the shown item under the pointer is %v, want its acc-soft %v", got, before)
	}
	plugin := f.box("core.settings-tab.plugin-item", "plugin:card")
	dot, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.dot", "plugin:card")
	if !ok {
		t.Fatal("the item of the enabled plugin card holds no dot")
	}
	if end := plugin.X + plugin.W - 8; dot.Bounds.X+dot.Bounds.W < end-1 || dot.Bounds.X+dot.Bounds.W > end+1 {
		t.Errorf("the dot ends at %v, want the end of its item %v less the padding 8", dot.Bounds.X+dot.Bounds.W, plugin.X+plugin.W)
	}
}
