package workbench_test

import "testing"

// The number of a stepper is .set-num inside .set-stepper and .c-num inside .c-stepper of the design: it fills the box inside its border,
// has no border of its own but the rule line at its start, and the box takes the focus color while the number has the focus
// (docs/spec/settings.md#controls).
func TestTheStepperNumberFillsTheBoxWithOnlyItsStartRule(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	box := f.box("core.settings-tab.stepper", "size")
	number := f.box("core.settings-tab.number-value", "size")
	palette := f.palette()
	bw := palette.BorderWidth
	if number.Y != box.Y+bw || number.H != box.H-2*bw {
		t.Errorf("the number stands at y %v and is %v high in the box at y %v of %v, want the box inside its border", number.Y, number.H, box.Y, box.H)
	}
	edge := opaque(palette.Edge)
	if got := f.pixelOf(number.X+number.W-bw/2, number.Y+number.H/2); near(got, edge) {
		t.Errorf("the number draws a border at its end, %v, want none", got)
	}
	if got := f.pixelOf(number.X+bw/2, number.Y+number.H/2); !near(got, opaque(palette.Rule)) {
		t.Errorf("the number starts with %v, want the rule line %v", got, opaque(palette.Rule))
	}
}
