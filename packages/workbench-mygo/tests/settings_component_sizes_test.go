package workbench_test

import (
	"encoding/json"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The stepper of the text size is one input control, exposed as core.settings-tab.stepper, and its box is the field height of the
// declaration (docs/spec/settings.md#controls).
func TestTheSizeStepperOfTheLookPageIsOneFieldHeightBox(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want, _ := declared.Metric("field-h")
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.stepper", "size")
	if !ok {
		t.Fatalf("no stepper box of the text size in %q", f.tester.Texts())
	}
	if got := node.Bounds.H; got != float32(want) {
		t.Fatalf("the stepper box of the text size is %v high, not the field height %v", got, want)
	}
}

// The search field is an input control, so its box is the field height of the declaration, 28 px (docs/spec/settings.md#controls).
func TestTheSearchFieldOfTheSettingsIsAFieldHeight(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "look"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want, _ := declared.Metric("field-h")
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.find")
	if !ok {
		t.Fatalf("no search field in %q", f.tester.Texts())
	}
	if got := node.Bounds.H; got != float32(want) {
		t.Fatalf("the search field is %v high, not the field height %v", got, want)
	}
}

// A select is an input control of the field height and the control column width (docs/spec/settings.md#rows).
func TestTheSelectOfTheLookPageIsAFieldHeightInTheControlColumn(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "look"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	height, _ := declared.Metric("field-h")
	width, _ := declared.Metric("set-control-w")
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.choice", "font")
	if !ok {
		t.Fatalf("no select of the font in %q", f.tester.Texts())
	}
	if node.Bounds.H != float32(height) || node.Bounds.W != float32(width) {
		t.Fatalf("the font select is %vx%v, not %vx%v", node.Bounds.W, node.Bounds.H, width, height)
	}
}

// The stepper of the text size is the design's stepper: each − and + button is the width step w-step of the scale, and the number box
// is the width step w-step-number, so the unit stands inside the box (docs/spec/settings.md#controls).
func TestTheSizeStepperButtonsAndNumberBoxAreTheDeclaredWidths(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	steps := declared.Scale.Steps(13, 10)
	step, number := steps["w-step"], steps["w-step-number"]
	for _, item := range []string{"size:down", "size:up"} {
		node := exposedNodeOf(f, "core.settings-tab.step", item)
		if got := node.Bounds.W; got != float32(step) {
			t.Fatalf("the stepper button %s is %v wide, not the step width %v", item, got, step)
		}
	}
	node := exposedNodeOf(f, "core.settings-tab.number-value", "size")
	if got := node.Bounds.W; got != float32(number) {
		t.Fatalf("the number box of the text size is %v wide, not the number width %v", got, number)
	}
}

// sizeValueOf is the value of the text size in the settings status.
func sizeValueOf(f *shellFixture) string {
	f.t.Helper()
	for _, control := range f.modal().Controls {
		if control.Key != nil && *control.Key == "size" && control.Value != nil {
			return *control.Value
		}
	}
	f.t.Fatal("no value of the text size in the settings status")
	return ""
}

// The plus button of the stepper takes no press at the upper bound, and the minus still takes one there (docs/spec/settings.md#controls).
func TestTheSizeStepperPlusTakesNoPressAtTheUpperBound(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	for range 200 {
		if exposedNodeOf(f, "core.settings-tab.step", "size:up").Actions&ui.ActionPress == 0 {
			break
		}
		f.click("core.settings-tab.step", "size:up")
		f.settle()
	}
	if exposedNodeOf(f, "core.settings-tab.step", "size:up").Actions&ui.ActionPress != 0 {
		t.Fatalf("the plus button of the text size takes a press at the value %s, the upper bound", sizeValueOf(f))
	}
	if exposedNodeOf(f, "core.settings-tab.step", "size:down").Actions&ui.ActionPress == 0 {
		t.Fatal("the minus button of the text size takes no press at the upper bound")
	}
}

// The number box takes a typed value and sends it when the person submits it, so the setting holds the value that was typed.
func TestTheSizeNumberBoxSendsTheTypedValueOnSubmit(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	f.click("core.settings-tab.number-value", "size")
	f.settle()
	f.tester.Key(0, ui.KeyEnd)
	for range 6 {
		f.tester.Key(0, ui.KeyBackspace)
	}
	f.settle()
	f.tester.Type("16")
	f.settle()
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if got := sizeValueOf(f); got != "16" {
		t.Fatalf("the text size is %s after a typed 16 and Enter, not 16", got)
	}
}

// The items of the window snapshot tell the disabled state of an element: at the upper bound the plus of the text size is disabled and the
// minus, which stands to its left, is not (docs/spec/exposure.md#window-snapshot).
func TestWindowSnapshotItemsTellTheDisabledPlusOfTheTextSize(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	for range 200 {
		if exposedNodeOf(f, "core.settings-tab.step", "size:up").Disabled {
			break
		}
		f.click("core.settings-tab.step", "size:up")
		f.settle()
	}
	var answer any
	var answerErr error
	answered := false
	f.shell.Registry().Reply("exposure.snapshot", json.RawMessage(`{"window": "main"}`), nil, func(result any, err error) {
		answer, answerErr, answered = result, err, true
	})
	f.settle()
	if !answered || answerErr != nil {
		t.Fatalf("the snapshot answered %v, error %v", answer, answerErr)
	}
	snapshot, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	var result struct {
		Groups []struct {
			Element []struct {
				Name  string `json:"name"`
				Items []struct {
					Disabled *bool          `json:"disabled"`
					Command  any            `json:"command"`
					Params   map[string]any `json:"params"`
					Rect     struct {
						X float64 `json:"x"`
					} `json:"rect"`
				} `json:"items"`
			} `json:"element"`
		} `json:"groups"`
	}
	if err := json.Unmarshal(snapshot, &result); err != nil {
		t.Fatal(err)
	}
	var buttons []struct {
		Disabled *bool
		X        float64
	}
	for _, row := range result.Groups[0].Element {
		if row.Name != "core.settings-tab.step" {
			continue
		}
		for _, item := range row.Items {
			if item.Command == "core.settings.change" && item.Params["key"] == "size" {
				buttons = append(buttons, struct {
					Disabled *bool
					X        float64
				}{item.Disabled, item.Rect.X})
			}
		}
	}
	if len(buttons) != 2 {
		t.Fatalf("the snapshot holds %d buttons of the text size, want the minus and the plus", len(buttons))
	}
	minus, plus := buttons[0], buttons[1]
	if plus.X < minus.X {
		minus, plus = plus, minus
	}
	if minus.Disabled == nil || plus.Disabled == nil {
		t.Fatal("a button of the text size in the snapshot carries no disabled")
	}
	if *minus.Disabled || !*plus.Disabled {
		t.Fatalf("the snapshot marks the minus disabled %v and the plus disabled %v, want false and true", *minus.Disabled, *plus.Disabled)
	}
}
