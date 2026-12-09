package workbench

import (
	"math"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

// iconLineWidth returns the drawn width of the lines of the SVG document of an icon at the drawn size: its stroke width times the size
// over the width of its view box.
func iconLineWidth(t *testing.T, document string, size float64) float64 {
	t.Helper()
	box := regexp.MustCompile(`viewBox="[-\d.]+ [-\d.]+ ([\d.]+) [\d.]+"`).FindStringSubmatch(document)
	stroke := regexp.MustCompile(`stroke-width="([\d.]+)"`).FindStringSubmatch(document)
	if box == nil || stroke == nil {
		t.Errorf("the icon document %q has no view box or stroke width", document)
		return 0
	}
	width, _ := strconv.ParseFloat(box[1], 64)
	line, _ := strconv.ParseFloat(stroke[1], 64)
	return line * size / width
}

// Each place that draws an icon names a stroke of iconStrokes, and the box and the shape come from the declared icon, so the drawn width
// of the lines, the stroke times the drawn size over the width of the box, stays the width that the place drew with the chrome metrics
// act-stroke, icon-stroke, activity-stroke and home-icon-stroke and the literal strokes before (F1987-6.9). One icon is drawn at two
// widths: panel-left at the act stroke in the title bar and at the icon stroke in the side fold of a card.
func TestEachPlaceDrawsItsIconAtTheWidthOfItsNamedStroke(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	m, err := readMetrics(declared)
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{metrics: m, options: ShellOptions{Declared: declared}}
	for _, place := range []struct {
		place, icon, stroke string
		head                bool
		size, width         float64
	}{
		{"a switch of the title bar", "panel-left", "act", false, float64(m.actIcon), 1.5 * 16 / 24},
		{"the gear of the settings chip", "settings", "act", false, float64(m.actIcon), 1.5 * 16 / 24},
		{"a tool of a card head", "card-split-x", "icon", true, float64(m.cardIcon), 1.3 * 14 / 16},
		{"the side fold of a card", "panel-left", "icon", false, float64(m.cardIcon), 1.3 * 14 / 24},
		{"an activity, per em of its name", "activity-running", "activity", false, float64(m.activityIconEm), 1.6 * 1.2 / 16},
		{"a notice", "notice-info", "icon", false, float64(m.noticeGlyph), 1.3 * 12 / 24},
		{"a row of the project home", "pin", "home", false, float64(m.actIcon), 1.6 * 16 / 16},
		{"the settings menu", "settings-look", "design", false, declared.ChromeNumber("set-menu-icon", "px"), 1.6 * 16 / 16},
		{"the arrows of a select", "control-select-arrows", "select", false, declared.PlainNumber("select-arrows-w", "px"), 1.1 * 7.5 / 7.5},
		{"the hide button of a sidebar head", "card-close", "icon", false, float64(m.cardIcon), 1.3 * 14 / 16},
	} {
		elements := declared.Icons[place.icon].SVG
		if place.head {
			elements = s.headIconElements(place.icon)
		}
		got := iconLineWidth(t, s.iconDocument(place.icon, place.stroke, elements), place.size)
		if math.Abs(got-place.width) > 1e-6 {
			t.Errorf("%s draws %s at the line width %g, not %g", place.place, place.icon, got, place.width)
		}
	}
}

// The width of a named stroke is the declared value of iconStrokes, also a changed one, and the box and the paint of a document follow
// the box and the shape of the declared icon: a filled icon has no stroke and an image keeps its own colors. The chrome metrics of the
// strokes and of the box of the logo are no longer declared.
func TestAnIconDocumentFollowsTheNamedStrokeAndTheDeclaredBoxAndShape(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	for name, want := range map[string]string{"act": "1.5", "icon": "1.3", "activity": "1.6", "home": "1.6", "design": "1.6", "select": "1.1"} {
		if got := declared.IconStroke(name); got != want {
			t.Errorf("the icon stroke %s is %q, not %q", name, got, want)
		}
	}
	for _, name := range []string{"act-stroke", "icon-stroke", "activity-stroke", "home-icon-stroke", "brand-logo-box"} {
		if _, ok := declared.chrome[name]; ok {
			t.Errorf("the chrome metric %s is still declared", name)
		}
	}
	changed := declared.WithIconStroke("act", "3")
	m, err := readMetrics(changed)
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{metrics: m, options: ShellOptions{Declared: changed}}
	if got := s.iconDocument("panel-left", "act", changed.Icons["panel-left"].SVG); !strings.Contains(got, `viewBox="0 0 24 24"`) || !strings.Contains(got, `stroke-width="3"`) {
		t.Errorf("panel-left at the changed act stroke is %q", got)
	}
	if got := s.iconDocument("card-more", "icon", changed.Icons["card-more"].SVG); !strings.Contains(got, `viewBox="0 0 16 16"`) || !strings.Contains(got, `fill="currentColor" stroke="none"`) || strings.Contains(got, "stroke-width") {
		t.Errorf("the filled card-more is %q", got)
	}
	got := s.iconDocument("brand-logo", "", changed.Icons["brand-logo"].SVG)
	root, _, _ := strings.Cut(got, ">")
	if !strings.Contains(root, `viewBox="0 0 323 80"`) || strings.Contains(root, "stroke") || strings.Contains(root, "fill") {
		t.Errorf("the root of the image brand-logo is %q", root)
	}
}
