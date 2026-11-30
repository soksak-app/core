package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// exposedNodeOf returns the element with the name and the item, found through the element tree of the window. The rows, the control
// areas and the labels of a settings page are not named, so the element tree holds no row box: the metrics of a row are judged from
// the controls only (docs/spec/settings.md#rows).
func exposedNodeOf(f *shellFixture, name, item string) ui.ElementNode {
	f.t.Helper()
	node, ok := exposedNode(f.tester.ElementTree(), name, item)
	if !ok {
		f.t.Fatalf("no element %s %q", name, item)
	}
	return node
}

// settingsMetricsPage opens the page of a settings test with a window tall enough to draw its rows.
func settingsMetricsPage(t *testing.T, section string) *shellFixture {
	t.Helper()
	f := settingsSection(t, section)
	f.tester.SetSize(1200, 3200)
	f.settle()
	return f
}

// The control column of every row has the same end, which is 260 points from the start of its column (docs/spec/settings.md#rows). The
// controls stand at the end of the column, so the select of font, the slider of gap and the switch of dim end at one x: the web grid
// right-aligns the controls of .set-row__control.
func TestTheControlColumnEndsAtOneXInEveryRow(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	font := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds
	end := font.X + font.W
	// The slider of gap ends with its value box, the input core.settings-tab.number-value that holds the value and the unit (docs/spec/settings.md#rows).
	value := exposedNodeOf(f, "core.settings-tab.number-value", "gap").Bounds
	if got := value.X + value.W; math.Abs(float64(got-end)) > 0.5 {
		t.Fatalf("the value box of gap ends at x %v, the select of font at %v", got, end)
	}
	dim := exposedNodeOf(f, "core.settings-tab.set", "dim").Bounds
	if got := dim.X + dim.W; math.Abs(float64(got-end)) > 0.5 {
		t.Fatalf("the switch of dim ends at x %v, the select of font at %v", got, end)
	}
}

// The control column is 260 points wide, and a control that fills it is 260 points wide (docs/spec/settings.md#rows).
func TestAControlThatFillsTheColumnIsTwoHundredSixtyPointsWide(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	if w := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds.W; math.Abs(float64(w-260)) > 0.5 {
		t.Fatalf("the select of font is %v wide, want the column of 260", w)
	}
}

// The set rows stand on the page without the card of a group, space-2 apart, and the button New set stands at its own width at the start
// of the line under them, as the design's .sets (docs/spec/settings.md#sidebar-sets).
func TestTheSetRowsStandWithoutACardAndNewSetAtTheStart(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	space2, _ := declared.Metric("space-2")
	padX, _ := declared.Metric("set-pad-x")
	pane := exposedNodeOf(f, "core.settings-tab.pane", "").Bounds
	cards := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set-card")
	if len(cards) == 0 {
		t.Fatal("the sets page draws no set card")
	}
	start := pane.X + float32(padX)
	for index, card := range cards {
		if math.Abs(float64(card.Bounds.X-start)) > 0.5 || math.Abs(float64(card.Bounds.W-(pane.W-2*float32(padX)))) > 0.5 {
			t.Errorf("the set card %d %+v does not fill the content of the pane from %v, inside the card of a group", index, card.Bounds, start)
		}
		if index > 0 {
			before := cards[index-1].Bounds
			if apart := card.Bounds.Y - (before.Y + before.H); math.Abs(float64(apart-float32(space2))) > 0.5 {
				t.Errorf("the set card %d starts %v below the card before it, not space-2 %v", index, apart, space2)
			}
		}
	}
	button := exposedNodeOf(f, "core.settings-tab.create", "sets:create").Bounds
	last := cards[len(cards)-1].Bounds
	if math.Abs(float64(button.X-start)) > 0.5 {
		t.Errorf("the button 새 세트 %+v starts at %v, not at the start %v of the set rows", button, button.X, start)
	}
	if apart := button.Y - (last.Y + last.H); math.Abs(float64(apart-float32(space2))) > 0.5 {
		t.Errorf("the button 새 세트 %+v stands %v below the last set card %+v, not space-2", button, apart, last)
	}
	if button.W >= last.W/2 {
		t.Errorf("the button 새 세트 is %v wide, not its own width", button.W)
	}
}

// An input and a select are 28 points high (docs/spec/settings.md#controls).
func TestAnInputAndASelectAreTwentyEightPointsHigh(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	if h := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds.H; math.Abs(float64(h-28)) > 0.5 {
		t.Fatalf("the select of font is %v high, want 28", h)
	}
}

// A small button (sm) is 24 points high (docs/spec/settings.md#controls). The button Edit of a set is a small button.
func TestASmallButtonIsTwentyFourPointsHigh(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	if h := exposedNodeOf(f, "core.settings-tab.edit", "edit:set-1").Bounds.H; math.Abs(float64(h-24)) > 0.5 {
		t.Fatalf("the small button 편집 is %v high, want 24", h)
	}
}
