package workbench_test

import (
	"encoding/json"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// lowestPaneRow returns the lowest bottom edge of the elements that lie in the columns of the pane and start inside its rectangle.
func lowestPaneRow(f *shellFixture, pane ui.Rect) float32 {
	var lowest float32
	var walk func(ns []ui.ElementNode)
	walk = func(ns []ui.ElementNode) {
		for _, n := range ns {
			inside := n.Bounds != pane && n.Bounds.H > 0 && n.Bounds.X >= pane.X-0.5 && n.Bounds.X+n.Bounds.W <= pane.X+pane.W+0.5 &&
				n.Bounds.Y >= pane.Y-0.5 && n.Bounds.Y < pane.Y+pane.H
			if inside && n.Bounds.Y+n.Bounds.H > lowest {
				lowest = n.Bounds.Y + n.Bounds.H
			}
			walk(n.Children)
		}
	}
	walk(f.tester.ElementTree())
	return lowest
}

// The pane of the installed plugins page, when its rows overflow it, ends below its last row at the end of the scroll by the bottom
// padding of the pane of the design, set-pane-pad-b (56), and the gap set-grp-gap (22) below the last group: the design gives every group
// .c-grp{margin-bottom:22px} inside .c-scroll{padding:16px 24px 56px}, and settingsSection draws the gap below every section as the page
// draws .set-group (docs/spec/settings.md#pages). The gap is measured in the coordinates of the content: the lowest row at the top of the
// scroll, moved up by the scroll range.
func TestTheSettingsPaneEndsFiftySixPointsBelowItsLastRowAtTheEndOfTheScroll(t *testing.T) {
	f := settingsSection(t, "plugins")
	f.tester.SetSize(1200, 360)
	f.settle()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("the installed plugins page holds no pane")
	}
	top := lowestPaneRow(f, pane.Bounds)
	f.tester.Scroll(pane.Bounds.X+300, pane.Bounds.Y+pane.Bounds.H/2, 0, 100000)
	f.settle()
	value, err := f.shell.Registry().Read("core.settings-tab")
	if err != nil {
		t.Fatal(err)
	}
	text, _ := json.Marshal(value)
	var status struct{ Scroll float64 }
	if err := json.Unmarshal(text, &status); err != nil {
		t.Fatal(err)
	}
	pane, _ = exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	want := declared.ChromeNumber("set-pane-pad-b", "px") + declared.ChromeNumber("set-grp-gap", "px")
	gap := float64(pane.Bounds.Y+pane.Bounds.H) - (float64(top) - status.Scroll)
	if math.Abs(gap-want) > 0.1 {
		t.Fatalf("the last row ends %.2f points above the pane at the end of its scroll, want %v", gap, want)
	}
}
