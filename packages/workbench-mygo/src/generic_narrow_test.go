package workbench

import (
	"encoding/json"
	"fmt"
	"testing"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The generic kinds at a narrow width (docs/spec/spec-renderer.md#generic-kinds, F2150), as the page and gpuikit draw them.

// narrowShell is a shell of the declared palette, metrics and scale, which draws the generic kinds without a window of its own.
func narrowShell(t *testing.T) *Shell {
	t.Helper()
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	m, err := readMetrics(declared)
	if err != nil {
		t.Fatal(err)
	}
	store, err := NewSettingsStore(nil, func(string, map[string]any, []string, func()) {})
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{settings: store, options: ShellOptions{Declared: declared}, palette: palette, metrics: m, binder: NewBinder(nil, nil), icons: iconCache{}}
	s.text = NewTextSize(shellText{s}, nil)
	return s
}

// A TextArea of rows whose draft is empty is as high as its whole hint wrapped at its width, as a draft of that text makes it
// (F2150.1): at 100 points, the field beside the send button of a room column of 168, the hint of the room needs more than its 2 rows.
func TestGenericTextAreaHoldsItsWholeHintAtANarrowWidth(t *testing.T) {
	const hint = "메시지… (Enter 전송, @이름 지목, @all 모두)"
	s := narrowShell(t)
	// The field of the probe: the room column of 168 points less the send button and the gap of the row.
	const width float32 = 100
	height := func(draft string) float32 {
		var field ui.Rect
		tester := ui.NewTester(func(c *ui.Context) {
			ui.Column(c).Width(width).Children(func() {
				s.genericTextArea(c, "room.input", &draft, hint, false, 2, 8).AfterLayout(func(r ui.Rect) { field = r })
			})
		}, 400, 400)
		tester.Frame()
		tester.Frame()
		return field.H
	}
	empty, typed := height(""), height(hint)
	if typed <= height("x") {
		t.Fatalf("a draft of the hint is %v high, no higher than its 2 rows: the probe needs a narrower field", typed)
	}
	if empty != typed {
		t.Fatalf("the empty field is %v high, want %v, the height of its hint as a draft", empty, typed)
	}
}

// probeRoute declares every element name of a probe surface and runs no press, as a mounted spec surface declares its elements.
type probeRoute struct{}

func (probeRoute) specDeclares(string) bool                   { return true }
func (probeRoute) specInvalidName(string) bool                { return false }
func (probeRoute) specDrawing() string                        { return "" }
func (probeRoute) specPress(string, string, string, any) bool { return true }

// A Row of wrap breaks its children into lines and a Select of shrink gives way to the room of its line, so the head of the room keeps its
// stop button whole and inside the column at the conversation width of 168 points (F2150.2).
func TestGenericRowOfWrapKeepsItsButtonWholeAtANarrowWidth(t *testing.T) {
	s := narrowShell(t)
	s.binder = NewBinder(NewRegistry(s.options.Declared), nil)
	s.binder.Route(probeRoute{})
	// The conversation column of the room in the default arrangement of two cards.
	const column float32 = 168
	head := `{"kind": "Row", "props": {"wrap": %v}, "children": [
	  {"kind": "Select", "expose": "room.group", "props": {"options": [{"value": "g", "label": "processing-agents-of-the-room"}], "now": "g", "shrink": %v}},
	  {"kind": "Badge", "props": {"text": "4명 작업 · 12분", "tone": "acc"}},
	  {"kind": "Button", "expose": "room.stop", "props": {"label": "대화 멈추기"}}]}`
	dispatcher := NewSpecDispatcher("mygo", func(string) {}, generatedSpecKinds())
	draw := func(wrap bool) (button, row ui.Rect) {
		surface, err := NewSpecSurface("probe", "tab-1", json.RawMessage(fmt.Sprintf(head, wrap, wrap)), sok.DefaultUICaps)
		if err != nil {
			t.Fatal(err)
		}
		surface.Offer("ui.state", json.RawMessage(`{"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}`), func(SpecReply, error) {})
		surface.Frame()
		tree := surface.Tree()
		tester := ui.NewTester(func(c *ui.Context) {
			ui.Column(c).Width(column).AfterLayout(func(r ui.Rect) { row = r }).Children(func() {
				dispatcher.Draw(s, c, "tab-1", tree)
			})
		}, 400, 400)
		tester.Frame()
		tester.Frame()
		for _, node := range tester.ElementTree() {
			if node.Role == ui.RoleButton && node.Label == "대화 멈추기" {
				button = node.Bounds
			}
		}
		return button, row
	}
	button, row := draw(true)
	if button.W == 0 {
		t.Fatal("the stop button is not drawn")
	}
	if button.X+button.W > row.X+row.W+0.5 {
		t.Fatalf("the stop button ends at %v, past the column at %v", button.X+button.W, row.X+row.W)
	}
	unbounded := ui.NewTester(func(c *ui.Context) {
		s.genericRow(c, func() { s.genericButton(c, "room.stop", "", "대화 멈추기", nil, false, "default") }, false, "none")
	}, 400, 400)
	unbounded.Frame()
	for _, node := range unbounded.ElementTree() {
		if node.Role == ui.RoleButton && button.W < node.Bounds.W-0.5 {
			t.Fatalf("the stop button is %v wide, cut from its %v", button.W, node.Bounds.W)
		}
	}
}

// A TextArea of rows is the field of lines of the components spec (genericTextArea, parts.lines): its rows are lines of the line height of
// the scale and its padding u-3 lies above and below them, as the page draws textarea.spec-textarea and gpuikit pads it, so an empty
// field of 2 rows with a hint of one line is 2 line boxes, 2 paddings and 2 borders high (#F2181): 50 points at the text size
// set-text 12.5, the line 1.45 and u-3 of 6.
func TestGenericTextAreaOfRowsHasTheLinesAndThePaddingOfThePage(t *testing.T) {
	s := narrowShell(t)
	// A column wide enough that the hint of the probe is one line.
	const width float32 = 600
	draft := ""
	var field ui.Rect
	tester := ui.NewTester(func(c *ui.Context) {
		ui.Column(c).Width(width).Children(func() {
			s.genericTextArea(c, "room.input", &draft, "메시지", false, 2, 8).AfterLayout(func(r ui.Rect) { field = r })
		})
	}, 800, 400)
	tester.Frame()
	tester.Frame()
	line := lineBox(s.metrics.setText, s.metrics.lineHeight)
	want := 2*line + 2*s.step("u-3") + 2*s.palette.BorderWidth
	if field.H < want-0.5 || field.H > want+0.5 {
		t.Fatalf("the empty field of 2 rows is %v high, want %v: 2 lines of %v, the padding u-3 %v twice and the border twice",
			field.H, want, line, s.step("u-3"))
	}
}

// The head band, the lines band and the foot band of a room stand in a Column of fill one gap u-3 apart, as the page and gpuikit draw
// them (#F2181): the measured room of mygo started its lines band 6 points lower than tauriv2 and gpuikit, with the same head, because the
// scroll Column of the lines left an empty Column node before it, which took one more gap of its parent. The
// lines band, the scroll region of the tree, starts below the stop button by the bottom padding u-4 and the border of the head and one
// gap u-3.
func TestTheBandsOfARoomStandOneGapApart(t *testing.T) {
	s := narrowShell(t)
	s.binder = NewBinder(NewRegistry(s.options.Declared), nil)
	s.binder.Route(probeRoute{})
	spec := `{"kind": "Column", "props": {"fill": true}, "children": [
	  {"kind": "Row", "props": {"wrap": true, "band": "head"}, "children": [{"kind": "Button", "expose": "room.stop", "props": {"label": "멈추기"}}]},
	  {"kind": "Column", "props": {"scroll": "y", "fill": true, "band": "lines"}, "children": [{"kind": "Text", "props": {"text": "첫 줄"}}]},
	  {"kind": "Column", "props": {"band": "foot"}, "children": [{"kind": "Button", "expose": "room.send", "props": {"label": "전송"}}]}]}`
	surface, err := NewSpecSurface("probe", "tab-1", json.RawMessage(spec), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	surface.Offer("ui.state", json.RawMessage(`{"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}`), func(SpecReply, error) {})
	surface.Frame()
	tree := surface.Tree()
	dispatcher := NewSpecDispatcher("mygo", func(string) {}, generatedSpecKinds())
	const seat float32 = 600
	tester := ui.NewTester(func(c *ui.Context) {
		ui.Column(c).Width(seat).Height(seat).Children(func() {
			s.cardSpecSurface(c, func() { dispatcher.Draw(s, c, "tab-1", tree) })
		})
	}, 800, 800)
	tester.Frame()
	tester.Frame()
	var stop, lines ui.Rect
	for _, node := range tester.ElementTree() {
		if node.Role == ui.RoleButton && node.Label == "멈추기" {
			stop = node.Bounds
		}
		if node.Role == ui.RoleScroll {
			lines = node.Bounds
		}
	}
	if stop.H == 0 || lines.H == 0 {
		t.Fatalf("the stop button %v or the lines band %v is not drawn", stop, lines)
	}
	want := s.step("u-4") + s.palette.BorderWidth + s.step("u-3")
	if got := lines.Y - (stop.Y + stop.H); got < want-0.5 || got > want+0.5 {
		t.Fatalf("the lines band starts %v below the stop button, want %v: the padding u-4 and the border of the head and the gap u-3", got, want)
	}
}
