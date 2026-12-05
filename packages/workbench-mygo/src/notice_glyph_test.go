package workbench

import (
	"fmt"
	"strings"
	"testing"
)

// A notice kind draws the icon that its name declares, and a kind without a declared icon is an error, because the kinds are a closed set
// (docs/spec/notifications.md#notices).
func TestNoticeGlyphNameDrawsTheProgressRingAndRefusesAKindWithoutAnIcon(t *testing.T) {
	icons := map[string]string{"notice-info": "<path/>", "notice-progress": "<path/>"}
	name, err := noticeGlyphName("progress", icons)
	if err != nil || name != "notice-progress" {
		t.Fatalf("progress glyph = %q, %v; want notice-progress", name, err)
	}
	if _, err := noticeGlyphName("bogus", icons); err == nil {
		t.Fatal("a kind without a declared icon was accepted")
	}
}

// The progress ring turns only while the desktop allows motion, and no other kind turns (docs/spec/notifications.md#notices).
func TestNoticeTurnsOnlyTheProgressRingUnderAllowedMotion(t *testing.T) {
	if !noticeTurns("progress", false) {
		t.Fatal("the progress ring does not turn when motion is allowed")
	}
	if noticeTurns("progress", true) {
		t.Fatal("the progress ring turns under reduced motion")
	}
	for _, kind := range []string{"info", "success", "warning", "error"} {
		if noticeTurns(kind, false) {
			t.Fatalf("the %s icon turns", kind)
		}
	}
}

// The notice icons stroke with the declared chrome metric icon-stroke, as the page workbench draws them (app.css of the page workbench,
// .toast__mark svg and .notice-center__close svg): the paint follows the declared value, also a changed one.
func TestNoticeIconsStrokeWithTheDeclaredIconStroke(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	stroke, ok := declared.Metric("icon-stroke")
	if !ok {
		t.Fatal("the chrome metric icon-stroke is not declared")
	}
	for _, c := range []struct {
		declared *Declarations
		want     string
	}{
		{declared, fmt.Sprintf(`stroke-width="%g"`, stroke)},
		{declared.WithChrome("icon-stroke", "1.7"), `stroke-width="1.7"`},
	} {
		m, err := readMetrics(c.declared)
		if err != nil {
			t.Fatal(err)
		}
		s := &Shell{metrics: m}
		if paint := s.noticeIconPaint(); !strings.Contains(paint, c.want) {
			t.Fatalf("notice icon paint = %s; want %s", paint, c.want)
		}
	}
}
