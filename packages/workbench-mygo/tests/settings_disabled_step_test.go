package workbench_test

import (
	"image/color"
	"math"
	"testing"
)

// stepShell opens the behavior page, which holds the notices group, with the toast dismiss delay at seconds in the scope the
// test names: the common scope enables the stepper, and the project scope disables it, as a global setting in a project.
func stepShell(t *testing.T, seconds float64, scope string) *shellFixture {
	t.Helper()
	project := storedProject(tab("tab-aaaaaa", "other"))
	stored := &storedHost{projects: []map[string]any{project}, common: map[string]any{
		"memorySaver": false, "autoDismissProblemToasts": true, "problemToastDismissSeconds": seconds,
	}}
	f := newTabShell(t, stored)
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.shellFixture.run("core.settings-tab.scope", map[string]any{"scope": scope})
	f.tester.SetSize(1200, 3200)
	f.settle()
	return f.shellFixture
}

func distance(a, b color.RGBA) int {
	abs := func(v int) int {
		if v < 0 {
			return -v
		}
		return v
	}
	return abs(int(a.R)-int(b.R)) + abs(int(a.G)-int(b.G)) + abs(int(a.B)-int(b.B))
}

// effectiveAlpha is the share of the enabled glyph ink that the glyph of the same step shows at its bound, by least squares over the
// strong ink of the step, inset from its edges so the divider of the stepper does not count (docs/spec/settings.md#controls).
func effectiveAlpha(t *testing.T, enabled, bound *shellFixture, item string) float64 {
	t.Helper()
	const step = "core.settings-tab.step"
	box := enabled.box(step, item)
	// The fill of the step lies inside its rounded corner; the corner is an edge pixel, not the fill.
	base := enabled.pixelOf(box.X+3, box.Y+3)
	var num, den float64
	points := 0
	for y := box.Y + 2; y < box.Y+box.H-2; y++ {
		for x := box.X + 4; x < box.X+box.W-4; x++ {
			top := enabled.pixelOf(x, y)
			if distance(top, base) <= 30 {
				continue
			}
			points++
			bbox := bound.box(step, item)
			bbase := bound.pixelOf(bbox.X+3, bbox.Y+3)
			got := bound.pixelOf(x-box.X+bbox.X, y-box.Y+bbox.Y)
			for _, ch := range [][4]int{
				{int(got.R), int(bbase.R), int(top.R), int(base.R)},
				{int(got.G), int(bbase.G), int(top.G), int(base.G)},
				{int(got.B), int(bbase.B), int(top.B), int(base.B)},
			} {
				ink := float64(ch[2] - ch[3])
				num += float64(ch[0]-ch[1]) * ink
				den += ink * ink
			}
		}
	}
	if points == 0 || den == 0 {
		t.Fatalf("the step %q has no strong ink to measure", item)
	}
	return num / den
}

// An enabled Stepper's button at its bound draws at the disabled opacity of a step, the alpha step alpha-4 of controlsStepButton
// (.c-step:disabled of the design).
func TestAnEnabledStepperButtonAtItsBoundDrawsAtTheDisabledStepOpacity(t *testing.T) {
	const item = "problemToastDismissSeconds:down"
	enabled := stepShell(t, 2, "common")
	bound := stepShell(t, 1, "common")
	if got := effectiveAlpha(t, enabled, bound, item); math.Abs(got-0.45) > 0.05 {
		t.Fatalf("the bound step %q of an enabled stepper shows %.3f of its ink, want 0.45 (alpha-4)", item, got)
	}
}

// A bound step inside a disabled Stepper draws its own alpha-4 over the dimming of the box, as the design draws .c-step:disabled inside
// .c-stepper.is-disabled.
func TestABoundStepInsideADisabledStepperDimsOverTheBox(t *testing.T) {
	const item = "problemToastDismissSeconds:down"
	enabled := stepShell(t, 2, "project")
	bound := stepShell(t, 1, "project")
	if got := effectiveAlpha(t, enabled, bound, item); math.Abs(got-0.45) > 0.05 {
		t.Fatalf("the bound step %q of a disabled stepper shows %.3f of its ink, want 0.45 (alpha-4 over the box)", item, got)
	}
}
