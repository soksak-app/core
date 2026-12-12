package workbench_test

import (
	"image/color"
	"testing"
)

// Only the card shows the focus: the active tab of the focused card draws its border in rule, as the active tab of every other card
// does, and never in the focus color (the design .tab.on of Main.dc.html; docs/spec/example-model.md#card-tabs, F2177-1, which
// supersedes F1798-405).
func TestTheActiveTabOfTheFocusedCardDrawsNoFocusBorder(t *testing.T) {
	f := quadShell(t)
	palette := f.palette()
	focus := color.RGBA{palette.Focus.R, palette.Focus.G, palette.Focus.B, 255}
	rule := color.RGBA{palette.Rule.R, palette.Rule.G, palette.Rule.B, 255}
	left := func(tab string) color.RGBA {
		f.tester.Frame()
		box, ok := exposedAll(f.tester.ElementTree(), "core.card.tab")[tab]
		if !ok {
			t.Fatalf("no drawn tab %s", tab)
		}
		return f.pixelOf(box.X+palette.BorderWidth/2, box.Y+box.H/2)
	}
	for _, step := range []struct{ card, focused, other string }{{"card-1", "t1", "t2"}, {"card-2", "t2", "t1"}} {
		f.run(t, "core.card.focus", `{"card": "`+step.card+`"}`)
		f.settle()
		for _, tab := range []string{step.focused, step.other} {
			got := left(tab)
			if got == focus {
				t.Fatalf("with %s focused the active tab %s draws the focus color", step.card, tab)
			}
			if got != rule {
				t.Fatalf("with %s focused the left edge of the active tab %s is %v, not the rule color %v", step.card, tab, got, rule)
			}
		}
	}
}
