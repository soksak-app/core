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

func (probeRoute) specDeclares(string) bool           { return true }
func (probeRoute) specInvalidName(string) bool         { return false }
func (probeRoute) specPress(string, string, any) bool { return true }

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
