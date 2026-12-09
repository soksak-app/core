package workbench_test

import "testing"

// The dot at the end of the menu item of an enabled plugin is the element core.settings-tab.dot with the item plugin:<id>, and it is
// 6 points square, the step u-3 of settingsMenuDot, as the design's .c-dot (docs/spec/settings.md#menu).
func TestTheEnabledPluginDotIsSixPointsSquare(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	dot, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.dot", "plugin:card")
	if !ok {
		t.Fatal("the menu item of the enabled plugin card holds no element core.settings-tab.dot")
	}
	if dot.Bounds.W != 6 || dot.Bounds.H != 6 {
		t.Fatalf("the dot is %v by %v points, want 6 by 6", dot.Bounds.W, dot.Bounds.H)
	}
}

// The dot of an enabled plugin is in the ok token, the background of .c-dot in the design and of .set-dot of the web tab.
func TestTheEnabledPluginDotIsInTheOkToken(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	dot, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.dot", "plugin:card")
	if !ok {
		t.Fatal("the menu item of the enabled plugin card holds no element core.settings-tab.dot")
	}
	want := opaque(f.palette().Ok)
	if got := f.pixelOf(dot.Bounds.X+dot.Bounds.W/2, dot.Bounds.Y+dot.Bounds.H/2); !near(got, want) {
		t.Fatalf("the dot is %v, want the ok token %v", got, want)
	}
}
