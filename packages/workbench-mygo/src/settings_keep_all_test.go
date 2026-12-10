package workbench

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// TestSettingsSurfaceKeepsWordsWhole checks the laid-out lines of Korean text inside settingsSurface against a Normal control at the same width.
func TestSettingsSurfaceKeepsWordsWhole(t *testing.T) {
	const content = "가나다라마 바사아자차 카타파하가 나다라마바사"
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	settingsShell := &Shell{
		options: ShellOptions{Declared: declared},
		metrics: metrics{setText: 14},
	}
	isHangul := func(r rune) bool { return r >= 0xAC00 && r <= 0xD7A3 }
	breaksBetweenHangul := func(starts []int) bool {
		runes := []rune(content)
		for _, start := range starts[1:] {
			if start > 0 && start < len(runes) && isHangul(runes[start-1]) && isHangul(runes[start]) {
				return true
			}
		}
		return false
	}
	testWrap := func(width int, keepAll bool) []int {
		var text = content
		var lines ui.TextLines
		ui.NewTester(func(c *ui.Context) {
			if keepAll {
				settingsShell.settingsSurface(c, func() {
					ui.TextArea(c, &text).TrackLines(&lines).FillWidth()
				})
			} else {
				ui.TextArea(c, &text).TrackLines(&lines).FillWidth()
			}
		}, width, 300).Frame()
		var starts []int
		for line := 0; line < lines.Count(); line++ {
			starts = append(starts, lines.Rows(line)...)
		}
		return starts
	}

	width := 180
	for ; width >= 40; width -= 5 {
		if breaksBetweenHangul(testWrap(width, false)) {
			break
		}
	}
	normalStarts := testWrap(width, false)
	if !breaksBetweenHangul(normalStarts) {
		t.Fatalf("Normal did not break between Hangul syllables at %dpx; row starts: %v", width, normalStarts)
	}
	settingsStarts := testWrap(width, true)
	if breaksBetweenHangul(settingsStarts) {
		t.Fatalf("settingsSurface split Hangul syllables at %dpx; row starts: %v", width, settingsStarts)
	}
	if len(settingsStarts) < 2 {
		t.Fatalf("settingsSurface text did not wrap at %dpx; row starts: %v", width, settingsStarts)
	}
}
