package workbench

import (
	"testing"

	"github.com/egoist/mygo/ui"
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
	s := &Shell{settings: store, options: ShellOptions{Declared: declared}, palette: palette, metrics: m, binder: NewBinder(nil, nil)}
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
