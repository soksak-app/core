package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The side form of the note stands its button under the text, at the start of the text, and the sections start under the room that the
// note and its margin take, whatever the length of the text (docs/spec/plugins.md#missing-plugins).
func TestTheButtonOfASidebarNoteStandsUnderItsText(t *testing.T) {
	var calls []call
	binder := recorder(t, &calls, append([]string{"core.plugins.enable"}, sidebarCommands...)...)
	glyph, err := ui.ParseSVG([]byte(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 2.2l6.2 11H1.8z"/></svg>`))
	if err != nil {
		t.Fatal(err)
	}
	metrics := sidebarMetrics
	metrics.Missing = workbench.MissingLook{Warn: ui.RGB(240, 163, 58), Text: 11.5, Gap: 6, Icon: 16, SideText: 12, SideLine: 1.35, SideCol: 16, SideMargin: 8, Glyph: glyph,
		Button: workbench.ButtonLook{Border: 1, Radius: 4, PadX: 8, Height: 24, Text: 12}}
	seatY := func(lines []workbench.MissingLine) (float32, *ui.Tester) {
		frame := listFrame()
		frame.MissingLines = lines
		var y float32 = -1
		tt := ui.NewTester(func(c *ui.Context) {
			workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, metrics, 240, 400, func(_ *ui.Context, seat workbench.SidebarSeat) {
				if seat.Visible && seat.Section == "fieldprobe.tree" {
					y = float32(seat.Box.Y)
				}
			})
		}, 240, 400)
		return y, tt
	}
	plain, _ := seatY(nil)
	line := workbench.MissingLine{Plugin: "gone", Count: 1, Title: "Gone(gone)", Text: "플러그인이 꺼져 있어 섹션 1개를 못 보여 준다. 플러그인을 켜면 섹션이 다시 보인다.",
		Note:   "Gone 플러그인이 꺼져 있어 섹션 1개를 못 보여 준다. 플러그인을 켜면 섹션이 다시 보인다",
		Action: &workbench.MissingAction{Label: "켜기", Command: "core.plugins.enable", Params: map[string]any{"plugin": "gone"}}}
	shifted, tt := seatY([]workbench.MissingLine{line})
	note := element(t, tt, "core.sidebar.missing", "left:gone").Bounds
	label, ok := nodeLabeled(tt.ElementTree(), line.Note)
	if !ok {
		t.Fatalf("no text of the note in %q", tt.Texts())
	}
	var button ui.Rect
	found := false
	for _, node := range exposedNodesOf(tt.ElementTree(), "core.sidebar.missing") {
		if node.Role == ui.RoleButton {
			button, found = node.Bounds, true
		}
	}
	if !found {
		t.Fatalf("the note has no button in %q", tt.Texts())
	}
	text := label.Bounds
	if button.Y < text.Y+text.H-0.5 || math.Abs(float64(button.X-text.X)) > 0.5 {
		t.Errorf("the button %+v does not stand under the text %+v at its start", button, text)
	}
	if button.H != metrics.Missing.Button.Height {
		t.Errorf("the button is %v high, not the small button height %v", button.H, metrics.Missing.Button.Height)
	}
	if got, want := shifted-plain, note.H+metrics.Missing.SideMargin; math.Abs(float64(got-want)) > 0.5 {
		t.Errorf("the note moves the sections by %v, not by its height and its margin %v", got, want)
	}
}

// missingLookOf is the look of the missing note at the declared lengths, with the warning color of the default theme and a small
// secondary Button, as the shell gives it to the sidebars.
func missingLookOf(t *testing.T, declared *workbench.Declarations) func() workbench.MissingLook {
	t.Helper()
	glyph, err := ui.ParseSVG([]byte(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 2.2l6.2 11H1.8z"/></svg>`))
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("no chrome metric %s", name)
		}
		return float32(value)
	}
	look := workbench.MissingLook{Warn: ui.RGB(240, 163, 58), Text: metric("miss-text"), Gap: metric("miss-gap"), Icon: metric("miss-icon"),
		SideText: metric("sidebar-miss-text"), SideLine: metric("sidebar-miss-lh"), SideCol: metric("sidebar-miss-col"), SideMargin: metric("space-2"), Glyph: glyph,
		Button: workbench.ButtonLook{Border: 1, PadX: metric("space-3"), Height: metric("button-sm-h"), Text: metric("text-control-at-base")}}
	return func() workbench.MissingLook { return look }
}
