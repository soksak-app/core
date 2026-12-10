package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The side menu is settingsMenu of docs/spec/components/settings.json: set-menu-w wide inside the padding set-menu-pad-x, so the search
// box on top, controlsSearchBox that holds the icon, the field and the hint, spans the menu less the padding on both sides
// (docs/spec/settings.md#menu, F1987-7.37, F1987-7.87).
func TestTheMenuIsSettingsMenuOfTheMenuWidth(t *testing.T) {
	f := settingsSection(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	width := float32(declared.ChromeNumber("set-menu-w", "px"))
	pad := float32(declared.ChromeNumber("set-menu-pad-x", "px"))
	search := exposedNodeOf(f, "core.settings-tab.search-box", "core.settings-tab.find").Bounds
	if want := width - 2*pad; search.W < want-f.palette().BorderWidth-1 || search.W > want+1 {
		t.Errorf("the search box is %v wide, want the menu %v less its padding %v and its end line", search.W, width, pad)
	}
}
