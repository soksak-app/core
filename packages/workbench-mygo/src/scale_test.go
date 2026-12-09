package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The scale of workbench.json gives the steps that the generated components read through s.step, the same steps as scaleOf of
// packages/workbench/scale.js (docs/spec/host-parity.md#the-scale).
func TestScaleStepsAreTheStepsOfThePage(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]float64{
		"u-1": 2, "u-2": 4, "u-3": 6, "u-4": 8, "u-6": 12, "u-8": 16, "u-12": 24, "u-16": 32, "u-24": 48, "u-32": 64,
		"r-0": 10, "r-1": 8, "r-2": 6, "r-3": 4, "r-4": 2,
		"size-caption": 10.5, "size-small": 11, "size-control": 12, "size-base": 13, "size-lead": 14, "size-title": 15, "size-heading": 17.5,
		"line-caption": 16, "line-small": 16, "line-control": 18, "line-base": 20, "line-lead": 22, "line-title": 22, "line-heading": 26,
		"line-loose-caption": 16, "line-loose-small": 17, "line-loose-control": 18, "line-loose-base": 20, "line-loose-lead": 21,
		"line-loose-title": 23, "line-loose-heading": 26,
		"mix-1": 8, "mix-2": 15, "mix-3": 25, "mix-4": 40, "mix-5": 55,
		"alpha-1": 0.08, "alpha-2": 0.15, "alpha-3": 0.25, "alpha-4": 0.45, "alpha-5": 0.5, "alpha-6": 0.7, "alpha-7": 0.35,
		"weight-regular": 400, "weight-strong": 600,
		"ratio-sidebar-edge": 0.3, "ratio-activity-icon": 1.2, "ratio-activity-gap": 0.5,
		"w-action": 56, "w-control": 264, "w-debug-card": 640, "w-launcher": 664, "w-project-column": 64,
		"w-menu": 208, "w-picker-min": 168, "w-picker": 264, "w-picker-grouped": 304, "w-search": 208, "w-reading": 600, "w-search-min": 200, "w-sort": 152, "w-order-select": 200, "w-account-kind": 112, "w-status-badge": 80, "w-swatch-min": 80, "w-label": 72, "w-side-name": 56, "w-step": 26, "w-step-number": 40, "w-number-box": 76,
		"bp-row-narrow": 480, "bp-row-stack": 320, "bp-room-head": 360, "ratio-row-label": 0.45, "ratio-bubble": 0.88,
	}
	got := declared.Scale.Steps(13, 10)
	if len(got) != len(want) {
		t.Fatalf("the scale gives %d steps; want %d: %v", len(got), len(want), got)
	}
	for name, value := range want {
		if got[name] != value {
			t.Errorf("%s = %v; want %v", name, got[name], value)
		}
	}
	at16 := declared.Scale.Steps(16, 4)
	for name, value := range map[string]float64{"size-caption": 12.5, "line-caption": 20, "size-heading": 22, "line-heading": 32, "line-loose-caption": 19, "line-loose-heading": 33, "r-1": 2, "r-2": 0, "u-4": 8} {
		if at16[name] != value {
			t.Errorf("at size 16 and radius 4, %s = %v; want %v", name, at16[name], value)
		}
	}
}

// A shell computes the steps once for a text size and a radius and keeps them until one of them changes, so a frame reads a step
// without computing the scale again.
func TestScaleStepsAreComputedOnceForATextSizeAndARadius(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	var cache scaleSteps
	first := cache.of(declared.Scale, 13, 10)
	first["u-1"] = -1
	if cache.of(declared.Scale, 13, 10)["u-1"] != -1 {
		t.Fatal("the same text size and radius computed the steps again")
	}
	if cache.of(declared.Scale, 14, 10)["u-1"] != 2 || cache.of(declared.Scale, 14, 10)["size-base"] != 14 {
		t.Fatal("a new text size kept the old steps")
	}
}

// A space step of the scale does not follow the text size or the radius, so the declarations read it by its name wherever a chrome
// length is read, and the chrome metrics hold no second name of it.
func TestTheDeclarationsReadASpaceStepAsAChromeLength(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	if value, ok := declared.Metric("u-2"); !ok || value != 4 {
		t.Fatalf("Metric(u-2) = %v, %v; want 4", value, ok)
	}
	if value := declared.ChromeNumber("u-6", "px"); value != 12 {
		t.Fatalf("ChromeNumber(u-6) = %v; want 12", value)
	}
	if _, ok := declared.Metric("u-2"); ok {
		t.Fatal("the chrome metrics still name u-2")
	}
}

// A width and a breakpoint are lengths named by their role, w-<role> and bp-<role>, each a multiple of the role step of units, and the
// rules refuse another (docs/spec/host-parity.md#the-scale).
func TestScaleRoleLengthsAreMultiplesOfTheRoleStep(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	rules := declared.Scale
	if rules.RoleStep != 4 {
		t.Fatalf("RoleStep = %d; want 4", rules.RoleStep)
	}
	rules.Width = map[string]float64{"menu": 208}
	rules.Breakpoint = map[string]float64{"narrow": 320}
	if err := rules.Check(); err != nil {
		t.Fatal(err)
	}
	steps := rules.Steps(16, 4)
	if steps["w-menu"] != 208 || steps["bp-narrow"] != 320 {
		t.Fatalf("w-menu = %v, bp-narrow = %v; want 208 and 320", steps["w-menu"], steps["bp-narrow"])
	}
	rules.Width = map[string]float64{"menu": 204}
	if err := rules.Check(); err == nil || err.Error() != "workbench.json: scale width menu 204 is no multiple of 8" {
		t.Fatalf("Check() = %v; want the width menu refused", err)
	}
	rules.Width = nil
	rules.Breakpoint = map[string]float64{"wide": 482}
	if err := rules.Check(); err == nil || err.Error() != "workbench.json: scale breakpoint wide 482 is no multiple of 8" {
		t.Fatalf("Check() = %v; want the breakpoint wide refused", err)
	}
}

// A color of a look at a mix step is color-mix of two theme colors at the percent of the step, and at an alpha step the theme color at
// the opacity of the step, as the page draws them (docs/spec/host-parity.md#the-scale).
func TestAColorAtAMixStepOrAnAlphaStepIsTheMixOfThePage(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	steps := declared.Scale.Steps(13, 10)
	white, black := ui.Color{R: 255, G: 255, B: 255, A: 255}, ui.Color{A: 255}
	if got := stepMix(steps, white, "mix-2", black); got != (ui.Color{R: 38, G: 38, B: 38, A: 255}) {
		t.Fatalf("mix-2 of white with black = %v; want 15%% white", got)
	}
	if got := stepAlpha(steps, white, "alpha-3"); got != (ui.Color{R: 255, G: 255, B: 255, A: 64}) {
		t.Fatalf("alpha-3 of white = %v; want a quarter of its opacity", got)
	}
}

// A design width is a width that the design draws exactly, outside the role step, as the step of a Stepper is 26
// (docs/design/settings-projects-plugins.html:227 .c-step); a name of both kinds and a width of no length are refused.
func TestScaleDesignWidthsAreOutsideTheRoleStep(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	rules := declared.Scale
	if rules.DesignWidth["step"] != 26 {
		t.Fatalf("designWidth step = %v; want 26", rules.DesignWidth["step"])
	}
	if err := rules.Check(); err != nil {
		t.Fatal(err)
	}
	if steps := rules.Steps(16, 4); steps["w-step"] != 26 {
		t.Fatalf("w-step = %v; want 26", steps["w-step"])
	}
	rules.Width = map[string]float64{"step": 24}
	if err := rules.Check(); err == nil || err.Error() != "workbench.json: scale design width step is a width of the role step too" {
		t.Fatalf("Check() = %v; want the name of both refused", err)
	}
	rules.Width = nil
	rules.DesignWidth = map[string]float64{"step": 0}
	if err := rules.Check(); err == nil || err.Error() != "workbench.json: scale design width step 0 is no length" {
		t.Fatalf("Check() = %v; want the width of no length refused", err)
	}
}

// specOpacities returns every opacity that a component spec of docs/spec/components names.
func specOpacities(t *testing.T) map[string]bool {
	t.Helper()
	files, err := filepath.Glob("../../../docs/spec/components/*.json")
	if err != nil || len(files) == 0 {
		t.Fatalf("the component specs: %v", err)
	}
	names := map[string]bool{}
	var walk func(any)
	walk = func(value any) {
		switch value := value.(type) {
		case []any:
			for _, inner := range value {
				walk(inner)
			}
		case map[string]any:
			for key, inner := range value {
				if name, ok := inner.(string); ok && key == "opacity" {
					names[name] = true
				}
				walk(inner)
			}
		}
	}
	for _, file := range files {
		text, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		var spec any
		if err := json.Unmarshal(text, &spec); err != nil {
			t.Fatalf("%s: %v", file, err)
		}
		walk(spec)
	}
	return names
}

// Every opacity that a component spec names resolves in mygo as the generated parts read it: an alpha step through s.step, any other
// name as a chrome number (docs/spec/host-parity.md#the-scale).
func TestEveryOpacityOfTheComponentSpecsResolves(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	steps := declared.Scale.Steps(13, 10)
	for name := range specOpacities(t) {
		var opacity float64
		if strings.HasPrefix(name, "alpha-") {
			opacity = steps[name]
		} else {
			func() {
				defer func() {
					if refusal := recover(); refusal != nil {
						t.Errorf("the opacity %s is no chrome number: %v", name, refusal)
					}
				}()
				opacity = declared.ChromeNumber(name, "")
			}()
		}
		if opacity <= 0 || opacity > 1 {
			t.Errorf("the opacity %s resolves to %v", name, opacity)
		}
	}
}
