package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A small button is the .c-btn.sm of the design (.set-btn--sm): button-sm-h high, its label at set-text-sm with set-btn-sm-pad at each
// side inside its border (docs/spec/settings.md#controls).
func TestASmallButtonHasTheSmallPaddingAndText(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float64 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no %s", name)
		}
		return value
	}
	height, pad, textSm := metric("button-sm-h"), metric("set-btn-sm-pad"), metric("set-text-sm")
	textBase := declared.ChromeNumber("text-base", "px")
	f := installedFixture(t)
	f.settle()
	border := float64(f.palette().BorderWidth)
	size := f.settingValues()["size"].(float64)
	button, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.plugins.update-all", "update-all")
	if !ok {
		t.Fatalf("no small button 모두 업데이트 in %q", f.tester.Texts())
	}
	var label float32
	ui.NewTester(func(c *ui.Context) {
		label, _ = c.MeasureText(0, ui.Span{Text: button.Label, Font: declared.ChromeValue("ui-font"), Size: float32(size * textSm / textBase), Weight: int(declared.ChromeNumber("set-btn-weight", ""))})
	}, 400, 300).Frame()
	if math.Abs(float64(button.Bounds.H)-height) > 0.01 {
		t.Errorf("the small button is %v high, want %v", button.Bounds.H, height)
	}
	if got, want := float64(button.Bounds.W-label), 2*(pad+border); math.Abs(got-want) > 0.05 {
		t.Errorf("the small button %q is %v wider than its label at set-text-sm, want %v", button.Label, got, want)
	}
}
