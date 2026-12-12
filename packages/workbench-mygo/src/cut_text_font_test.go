package workbench

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// drawCutText draws its text in the family that it measures the text in, as a tab name of a card is measured and drawn in the font of
// card-tab-font (#F2181): it measured the name in family and drew it in the font of its parent, so the name of the room tab came out
// in the mono font of the font setting, 4.1 points wider than on the page.
func TestCutTextIsDrawnInTheFamilyItIsMeasuredIn(t *testing.T) {
	const text = "에이전트 클럽하우스"
	const size, line float32 = 11.5, 1.45
	sans, mono := "ui-sans-serif,-apple-system,'Segoe UI',sans-serif", "ui-monospace,SFMono-Regular,Menlo,monospace"
	for _, family := range []string{sans, mono} {
		var drawn float32
		var want float32
		tester := ui.NewTester(func(c *ui.Context) {
			ui.Row(c).Font(mono).Children(func() {
				want = textWidth(c, text, size, family)
				ui.Box(c).AfterLayout(func(r ui.Rect) { drawn = r.W }).Children(func() {
					drawCutText(c, text, size, line, family, ui.Color{}, 400)
				})
			})
		}, 600, 100)
		tester.Frame()
		tester.Frame()
		if drawn < want-0.5 || drawn > want+0.5 {
			t.Fatalf("the text cut for %s draws %v wide inside a row of the mono font, want %v, its width in that family", family, drawn, want)
		}
	}
}
