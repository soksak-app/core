package workbench_test

import (
	"strconv"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// searchDesignColor reads a #rrggbb token of the settings design into a color.
func searchDesignColor(t *testing.T, hex string) ui.Color {
	t.Helper()
	if len(hex) != 7 || hex[0] != '#' {
		t.Fatalf("color token %q is not #rrggbb", hex)
	}
	var channels [3]uint8
	for i := range channels {
		v, err := strconv.ParseUint(hex[1+2*i:3+2*i], 16, 8)
		if err != nil {
			t.Fatalf("color token %q: %v", hex, err)
		}
		channels[i] = uint8(v)
	}
	return ui.Color{R: channels[0], G: channels[1], B: channels[2], A: 255}
}

// The search field of the settings is the design .c-search, .c-input and .c-kbd of docs/design/settings-projects-plugins.html. This table holds every value
// the field reads: each length is the declaration of the design, and each color is the token of the midnight theme in dark mode, which
// the Search keys read through the palette (muted, edge, bg, fg, rail). Every mismatch is reported.
func TestTheSearchFieldDrawsTheDesignValues(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "look"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	lengths := []struct {
		metric string
		want   float64
	}{
		{"field-h", 28},
		{"set-r", 6},
		{"set-search-icon-x", 9},
		{"set-search-pad-start", 30},
		{"set-search-pad-end", 44},
		{"set-menu-icon", 16},
		{"set-text", 12.5},
		{"set-kbd-x", 6},
		{"set-kbd-h", 18},
		{"set-text-kbd", 10.5},
		{"set-kbd-line", 16},
		{"set-r-in", 4},
		{"u-2", 4},
		{"set-focus-ring", 3},
	}
	for _, l := range lengths {
		got, ok := declared.Metric(l.metric)
		if !ok {
			t.Errorf("%s is not declared", l.metric)
			continue
		}
		if got != l.want {
			t.Errorf("%s is %v, not the design value %v", l.metric, got, l.want)
		}
	}
	pal := f.palette()
	colors := []struct {
		role string
		got  ui.Color
		hex  string
	}{
		{"the icon, the placeholder and the key text (design fg3)", pal.Muted, "#888a96"},
		{"the field fill (design bg3)", pal.Bg, "#0e0f15"},
		{"the field border and the key border (design line2)", pal.Edge, "#33364d"},
		{"the field text (design fg)", pal.Fg, "#ececef"},
		{"the focus border (design acc)", pal.Rail, "#7b82ff"},
	}
	for _, c := range colors {
		want := searchDesignColor(t, c.hex)
		if c.got != want {
			t.Errorf("%s is #%02x%02x%02x, not the design value %s", c.role, c.got.R, c.got.G, c.got.B, c.hex)
		}
	}
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.find")
	if !ok {
		t.Fatalf("no search field in %q", f.tester.Texts())
	}
	if want, _ := declared.Metric("field-h"); node.Bounds.H != float32(want) {
		t.Errorf("the search field is %v high, not the field height %v", node.Bounds.H, want)
	}
}
