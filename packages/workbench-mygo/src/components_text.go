// The text measures of the components of the mygo workbench: the width of a text on one line, which a page reads to lay out the
// objects that a component draws with that text, and the lines that a text of kept breaks shows.
package workbench

import (
	"strings"

	"github.com/egoist/mygo/ui"
)

// spanWidth is the width of span on one line.
func spanWidth(c *ui.Context, span ui.Span) float32 {
	width, _ := c.MeasureText(0, span) // silent: the second result is the height, which a width does not read.
	return width
}

// textWidth is the width of text on one line in the font family at size.
func textWidth(c *ui.Context, text string, size float32, family string) float32 {
	return spanWidth(c, ui.Span{Text: text, Size: size, Font: family})
}

// keptLines returns the text of a generated text that keeps its breaks, one paragraph, which holds no blank line: each line without the
// space at its ends and with one space between words, and no empty line, so a run of newlines is one break
// (docs/spec/host-parity.md#components-from-one-spec).
func keptLines(text string) string {
	kept := make([]string, 0, strings.Count(text, "\n")+1)
	for _, line := range strings.Split(text, "\n") {
		if words := strings.Fields(line); len(words) > 0 {
			kept = append(kept, strings.Join(words, " "))
		}
	}
	return strings.Join(kept, "\n")
}

// pathBreaks returns the drawn text of a generated text of a path with a zero-width space after each space, hyphen, slash and backslash,
// so the line breaks after them (docs/spec/settings.md#page-head).
func pathBreaks(text string) string {
	return strings.NewReplacer(" ", " \u200b", "-", "-\u200b", "/", "/\u200b", "\\", "\\\u200b").Replace(text)
}

// fitHint keeps field, an empty text area of least rows and most lines, at least as many lines high as its whole placeholder hint wraps
// into at the width of its content, in the font family at size, as a draft of that text makes it (F2150.1): mygo wraps the placeholder
// of a text area but sizes the area by its value only. The area keeps its own line height: only its least lines change. across is the
// padding and the border of the field across it. The width is that of the last frame, so a change of the width asks for one more frame,
// which fits the new wrap.
func (s *Shell) fitHint(c *ui.Context, field ui.Element, hint, family string, size float32, rows, most int, across float32) {
	width := ui.Local(field, "fitHint", func() float32 { return 0 })
	if *width > across {
		lines := len(ui.ShapeText(hint, ui.Font{Family: family, Size: size, Lang: c.Locale()}, *width-across).Lines())
		field.Lines(min(max(rows, lines), most), most)
	}
	field.AfterLayout(func(r ui.Rect) {
		if r.W != *width {
			*width = r.W
			c.Invalidate()
		}
	})
}
