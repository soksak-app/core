package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The description of a row stands under its label in the label column, which ends where the control column starts, so the text does
// not run under the controls (docs/spec/settings.md#rows).
func TestTheDescriptionOfARowStandsUnderItsLabelInTheLabelColumn(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	nodes := f.tester.ElementTree()
	label, ok := setupRowTextNode(nodes, "통로")
	if !ok {
		t.Fatal("no label 통로")
	}
	description, ok := setupRowTextNode(nodes, "카드 사이 간격. 0이면 카드가 선 하나를 공유한다.")
	if !ok {
		t.Fatalf("no description of gap; the texts are %q", f.tester.Texts())
	}
	controlX := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds.X
	if math.Abs(float64(description.Bounds.X-label.Bounds.X)) > 0.5 {
		t.Fatalf("the description starts at x %v, the label at %v", description.Bounds.X, label.Bounds.X)
	}
	if right := description.Bounds.X + description.Bounds.W; right > controlX-0.5 {
		t.Fatalf("the description ends at x %v, past the control column that starts at %v", right, controlX)
	}
}

// A control stands at the end of the control column, which is 260 points wide (docs/spec/settings.md#rows): the switch of dim ends where
// the select of font ends.
func TestAControlStandsAtTheEndOfTheControlColumn(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	font := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds
	dim := exposedNodeOf(f, "core.settings-tab.set", "dim").Bounds
	if math.Abs(float64((dim.X+dim.W)-(font.X+font.W))) > 0.5 {
		t.Fatalf("the switch of dim ends at x %v, the select of font at %v", dim.X+dim.W, font.X+font.W)
	}
}

// A dependent row is the sub row of the design (.c-row.sub, docs/spec/settings.md#dependency-and-validation-rules): its label starts
// set-row-sub-pad inside the box, set-row-sub-pad less set-row-pad-x right of the label of quietToasts, an independent row of the same
// page, and a branch line in the line2 color runs down set-row-sub-branch-x inside the row to its middle and turns toward the row,
// set-row-sub-branch-w wide.
func TestADependentRowIsTheSubRowOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no %s", name)
		}
		return float32(value)
	}
	padX, subPad := metric("set-row-pad-x"), metric("set-row-sub-pad")
	branchX, branchW, branchR := metric("set-row-sub-branch-x"), metric("set-row-sub-branch-w"), metric("set-row-sub-branch-r")
	nodes := f.tester.ElementTree()
	independent, ok := setupRowTextNode(nodes, "조용히")
	if !ok {
		t.Fatal("no label 조용히")
	}
	dependent, ok := setupRowTextNode(nodes, "숨긴 뒤 내리기까지")
	if !ok {
		t.Fatal("no label 숨긴 뒤 내리기까지")
	}
	if got := dependent.Bounds.X - independent.Bounds.X; math.Abs(float64(got-(subPad-padX))) > 0.5 {
		t.Fatalf("the dependent label starts %v points right of the independent one, want set-row-sub-pad %v less set-row-pad-x %v", got, subPad, padX)
	}
	palette := f.palette()
	line, bw := opaque(palette.Line2), palette.BorderWidth
	drawn := func(x, y float32) bool {
		for _, dx := range []float32{-0.5, 0, 0.5} {
			for _, dy := range []float32{-0.5, 0, 0.5} {
				p := f.pixelOf(x+dx, y+dy)
				if d := func(a, b uint8) bool { return int(a)-int(b) < 12 && int(b)-int(a) < 12 }; d(p.R, line.R) && d(p.G, line.G) && d(p.B, line.B) {
					return true
				}
			}
		}
		return false
	}
	// The box starts set-row-pad-x before the independent label; the middle of the dependent row is the middle of its control.
	box := independent.Bounds.X - padX
	control := exposedNodeOf(f, "core.settings-tab.set", "memorySaverDelay").Bounds
	middle := control.Y + control.H/2
	if x, y := box+branchX+bw/2, middle-branchR-3; !drawn(x, y) {
		t.Fatalf("no branch line in the line2 color %v at x %v, y %v above the middle %v of the dependent row; the pixel is %v", line, x, y, middle, f.pixelOf(x, y))
	}
	if x, y := box+branchX+branchW-1, middle-bw/2; !drawn(x, y) {
		t.Fatalf("the branch line does not turn toward the row at x %v, y %v; the pixel is %v", x, y, f.pixelOf(x, y))
	}
	if x, y := box+branchX+branchW+3, middle-bw/2; drawn(x, y) {
		t.Fatalf("the branch line runs past set-row-sub-branch-w %v at x %v, y %v", branchW, x, y)
	}
}

// A dependent row whose parent is off takes no press in its control (docs/spec/settings.md#rows): the delay of the memory saver takes
// presses while the saver is on and takes none while it is off.
func TestADependentRowIsDisabledWhileItsParentIsOff(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	// A disabled slider has no increment action in the element tree. The delay is the slider core.settings-tab.set of memorySaverDelay
	// (docs/spec/settings.md#rows).
	delayPresses := func() bool {
		t.Helper()
		return exposedNodeOf(f, "core.settings-tab.set", "memorySaverDelay").Actions&ui.ActionIncrement != 0
	}
	if !delayPresses() {
		t.Fatal("the delay takes no press while the memory saver is on")
	}
	f.run("core.settings.change", map[string]any{"key": "memorySaver", "scope": "common", "value": false})
	f.settle()
	if delayPresses() {
		t.Fatal("the delay takes a press while the memory saver is off")
	}
}

// The label column takes the width that the control column leaves, less the gap of the row (docs/spec/settings.md#rows): the name of the fixture row
// ends one set-row-gap before the control column of font, the gap between label and control of a row in the box of a section.
func TestTheLabelColumnTakesTheWidthThatTheControlColumnLeaves(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	gap, _ := declared.Metric("set-row-gap")
	label, ok := setupRowTextNode(f.tester.ElementTree(), "통로")
	if !ok {
		t.Fatal("no label 통로")
	}
	controlX := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds.X
	if right := label.Bounds.X + label.Bounds.W; math.Abs(float64(right)-(float64(controlX)-gap)) > 0.5 {
		t.Fatalf("the label ends at x %v, want one gap before the control column at %v", right, controlX)
	}
}
