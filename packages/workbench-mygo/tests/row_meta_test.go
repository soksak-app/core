package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The meta of a row is two lines, the space count and the date, right-aligned in one block (docs/design/settings-projects-plugins.html, .home-row__meta:
// text-align right, one block below the name line).
func TestTheRowMetaIsTwoRightAlignedLines(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	space, ok := f.tester.Find("스페이스 1")
	if !ok {
		t.Fatalf("the rows show no space count")
	}
	date, ok := f.tester.Find("오늘")
	if !ok {
		t.Fatalf("the rows show no date")
	}
	if date.Y < space.Y+space.H-0.5 {
		t.Fatalf("the date starts at %v, above the end of the space count line at %v: the meta is not two lines", date.Y, space.Y+space.H)
	}
	if right := date.X + date.W - (space.X + space.W); math.Abs(float64(right)) > 0.5 {
		t.Fatalf("the date ends %v from the end of the space count, want 0: the meta is not right-aligned", right)
	}
	// The meta text takes the settings font stack, as every text of the shell does (the shell sets the theme font from the font
	// setting, and the meta sets no family). A box narrower than the natural width clips the text, so the count's box must be at least
	// the width that the same measurer gives the text at its own font and size.
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	font := catalog.Stack(values["font"].(string))
	// The count is drawn at the set-text-help size of the declaration, the size that the home row passes to its text.
	size := float32(declared.ChromeNumber("set-text-help", "px"))
	var natural float32
	ui.NewTester(func(c *ui.Context) {
		natural, _ = c.MeasureText(0, ui.Span{Text: "스페이스 1", Font: font, Size: size})
	}, 400, 300).Frame()
	if space.W+0.5 < natural {
		t.Fatalf("the space count is %.2f wide, narrower than its natural width %.2f at %.2f points: the text is clipped", space.W, natural, size)
	}
	if math.Abs(float64(space.W-natural)) > 0.5 {
		t.Fatalf("the space count is %.2f wide, want its natural width %.2f: the column gives the text more or less than it needs", space.W, natural)
	}
}
