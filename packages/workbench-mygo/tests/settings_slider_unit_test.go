package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The unit of a slider keeps its whole text beside the number that fills the value box: the box ends with the unit at its natural width
// before the end padding u-4 and the border, as flex:none of the unit on the page (docs/spec/settings.md#controls).
func TestTheUnitOfASliderKeepsItsWholeText(t *testing.T) {
	f := opened(t)
	f.tester.SetSize(1200, 2400)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	tree := f.tester.ElementTree()
	box, ok := exposedNode(tree, "core.settings-tab.number-box", "gap")
	if !ok {
		t.Fatal("the page has no value box core.settings-tab.number-box gap")
	}
	field, ok := exposedNode(tree, "core.settings-tab.number-value", "gap")
	if !ok {
		t.Fatal("the page has no value field core.settings-tab.number-value gap")
	}
	size, ok := declared.Metric("set-text-xs")
	if !ok {
		t.Fatal("workbench.json declares no metric set-text-xs")
	}
	var natural float32
	ui.NewTester(func(c *ui.Context) {
		natural, _ = c.MeasureText(0, ui.Span{Text: "px", Font: declared.ChromeValue("ui-font"), Size: float32(size)})
	}, 400, 300).Frame()
	scale := declared.Scale.Steps(13, 10)
	end := box.Bounds.X + box.Bounds.W - 1 - float32(scale["u-4"])
	start := field.Bounds.X + field.Bounds.W + float32(scale["u-1"])
	if width := end - start; width < natural-.1 {
		t.Fatalf("the unit has %v points beside the number, want its text %v wide", width, natural)
	}
}
