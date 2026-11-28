package workbench

import (
	"slices"
	"testing"
)

// The look page rows, choices and ranges follow the spec: the select box of the mode, the five fonts, the slider ranges of the gap and the radius,
// the stepper range of the size, the thirteen text size steps and the rows of the shape and display groups (docs/spec/settings.md#pages).
func TestTheLookPageRowsFollowTheSpec(t *testing.T) {
	groups := lookModel(t)
	var shape, display []string
	for _, g := range groups {
		for _, r := range g.rows {
			if g.name == "형태" {
				shape = append(shape, r.name)
			}
			if g.name == "표시" {
				display = append(display, r.name)
			}
		}
	}
	if !slices.Equal(shape, []string{"통로", "모서리", "폰트", "글자 크기", "글자 크기 단계"}) {
		t.Fatalf("shape rows = %v", shape)
	}
	if !slices.Equal(display, []string{"포커스 표시", "경계선", "포커스 밖 흐리게"}) {
		t.Fatalf("display rows = %v", display)
	}
	mode, _ := lookControl(groups, "mode")
	if mode.kind != controlSelect || !slices.Equal(mode.Options, []string{"dark", "light", "system"}) || mode.labels["dark"] != "어두움" || mode.labels["light"] != "밝음" || mode.labels["system"] != "시스템 따름" {
		t.Fatalf("mode kind=%v options=%v labels=%v", mode.kind, mode.Options, mode.labels)
	}
	font, _ := lookControl(groups, "font")
	if font.kind != controlSelect || !slices.Equal(font.Options, []string{"mono-system", "mono-jet", "mono-d2coding", "sans-system"}) {
		t.Fatalf("font kind=%v options=%v", font.kind, font.Options)
	}
	if font.labels["mono-d2coding"] != "D2Coding" || font.labels["sans-system"] != "시스템 기본" {
		t.Fatalf("font labels = %v", font.labels)
	}
	for _, c := range []struct {
		key    string
		lo, hi float64
	}{{"gap", 0, 32}, {"radius", 0, 20}} {
		ctl, _ := lookControl(groups, c.key)
		if ctl.kind != controlSlider || ctl.lo != c.lo || ctl.hi != c.hi {
			t.Fatalf("%s kind=%v lo=%v hi=%v", c.key, ctl.kind, ctl.lo, ctl.hi)
		}
	}
	size, _ := lookControl(groups, "size")
	if size.lo != 10 || size.hi != 20 {
		t.Fatalf("size lo=%v hi=%v", size.lo, size.hi)
	}
	ts, _ := lookControl(groups, "textSize")
	if len(ts.Options) != 13 {
		t.Fatalf("textSize options = %v", ts.Options)
	}
}
