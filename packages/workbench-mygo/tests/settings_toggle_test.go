package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A switch of the settings tab is the Toggle of the component set (.set-toggle of packages/workbench/settings.css): the declared size
// set-toggle-w by set-toggle-h, a knob of set-knob at set-knob-inset, the track in edge and the knob in fg while off, and the track in
// rail and the knob in acc-fg at the end of the track while on (docs/spec/settings.md#controls).
func TestASwitchIsTheToggleOfTheComponentSet(t *testing.T) {
	f := opened(t)
	f.tester.SetSize(1200, 2400)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no metric %s", name)
		}
		return float32(value)
	}
	w, h, knob, inset := metric("set-toggle-w"), metric("set-toggle-h"), metric("set-knob"), metric("set-knob-inset")
	palette := f.palette()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "dim")
	if !ok {
		t.Fatal("the page has no switch dim")
	}
	box := node.Bounds
	if box.W != w || box.H != h {
		t.Fatalf("the switch is %v by %v, want set-toggle-w %v by set-toggle-h %v", box.W, box.H, w, h)
	}
	y := box.Y + box.H/2
	if got := f.pixelOf(box.X+inset+knob/2, y); got != opaque(palette.Fg) {
		t.Errorf("the knob of the off switch is %v, want fg %v", got, opaque(palette.Fg))
	}
	if got := f.pixelOf(box.X+box.W-inset/2, y); got != opaque(palette.Edge) {
		t.Errorf("the track of the off switch is %v, want edge %v", got, opaque(palette.Edge))
	}
	f.click("core.settings-tab.set", "dim")
	node, _ = exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "dim")
	box = node.Bounds
	y = box.Y + box.H/2
	if got := f.pixelOf(box.X+box.W-inset-knob/2, y); got != opaque(palette.AccFg) {
		t.Errorf("the knob of the on switch is %v, want acc-fg %v", got, opaque(palette.AccFg))
	}
	if got := f.pixelOf(box.X+inset/2, y); got != opaque(palette.Rail) {
		t.Errorf("the track of the on switch is %v, want rail %v", got, opaque(palette.Rail))
	}
}
