// The text measures of the components of the mygo workbench: the width of a text on one line, which a page reads to lay out the
// objects that a component draws with that text.
package workbench

import (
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
