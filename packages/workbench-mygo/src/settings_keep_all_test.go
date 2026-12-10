package workbench

import (
	"os"
	"strings"
	"testing"
	"unicode/utf16"

	"github.com/egoist/mygo/ui"
)

// TestSettingsSurfaceKeepsWordsWhole checks that the settings surface gives its text KeepAll: no wrapped line boundary may split two
// Hangul syllables. At the same width, the Normal control must split a Hangul word, proving that the test exercises wrapping.
func TestSettingsSurfaceKeepsWordsWhole(t *testing.T) {
	const content = "가나다라마바사 아자차카타파하 가나다라마바사"
	src, err := os.ReadFile("components_settings.go")
	if err != nil {
		t.Fatal(err)
	}
	const head = "func (s *Shell) settingsSurface("
	source := string(src)
	start := strings.Index(source, head)
	if start < 0 {
		t.Fatal("settingsSurface is not in components_settings.go")
	}
	body := source[start:]
	if end := strings.Index(body, "\n}\n"); end >= 0 {
		body = body[:end]
	}
	surfaceKeepsAll := strings.Contains(body, "ui.Column(c)") && strings.Contains(body, ".KeepAll()")
	isHangul := func(r rune) bool { return r >= 0xAC00 && r <= 0xD7AF }
	betweenHangul := func(lines []ui.TextLine) bool {
		units := utf16.Encode([]rune(content))
		for i := 0; i+1 < len(lines); i++ {
			boundary := lines[i].End
			if boundary == 0 || boundary >= len(units) {
				continue
			}
			left := utf16.Decode(units[boundary-1 : boundary])
			right := utf16.Decode(units[boundary : boundary+1])
			if len(left) == 1 && len(right) == 1 && isHangul(left[0]) && isHangul(right[0]) {
				return true
			}
		}
		return false
	}
	shape := func(width float32, keepAll bool) []ui.TextLine {
		return ui.ShapeRichTextWith([]ui.Span{{Text: content, Size: 14}}, ui.Font{Size: 14}, ui.TextShape{Width: width, KeepAll: keepAll}).Lines()
	}

	var width float32
	for width = 200; width > 40; width -= 5 {
		if betweenHangul(shape(width, false)) {
			break
		}
	}
	if !betweenHangul(shape(width, false)) {
		t.Fatalf("Normal did not break between Hangul syllables at %vpx", width)
	}
	keepLines := shape(width, surfaceKeepsAll)
	if betweenHangul(keepLines) {
		t.Fatalf("settingsSurface split Hangul syllables at %vpx: %+v", width, keepLines)
	}
	if len(keepLines) < 2 {
		t.Fatalf("settingsSurface text did not wrap at %vpx", width)
	}
}
