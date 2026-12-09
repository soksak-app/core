package workbench

import (
	"math"

	"github.com/egoist/mygo/ui"
)

// hueColor is the color of the hue of the hash of text at the shares saturation and lightness, hsl(hue saturation lightness), converted
// from HSL to RGB, as the mark of a project draws the hue of its id (docs/spec/projects.md#mark, F1987-34.05).
func hueColor(text string, saturation, lightness float32) ui.Color {
	chroma := (1 - math.Abs(2*float64(lightness)-1)) * float64(saturation)
	hp := float64(hue(text)) / 60
	x := chroma * (1 - math.Abs(math.Mod(hp, 2)-1))
	m := float64(lightness) - chroma/2
	var r, g, b float64
	switch int(hp) {
	case 0:
		r, g, b = chroma, x, 0
	case 1:
		r, g, b = x, chroma, 0
	case 2:
		r, g, b = 0, chroma, x
	case 3:
		r, g, b = 0, x, chroma
	case 4:
		r, g, b = x, 0, chroma
	default:
		r, g, b = chroma, 0, x
	}
	return ui.Color{R: uint8(math.Round((r + m) * 255)), G: uint8(math.Round((g + m) * 255)), B: uint8(math.Round((b + m) * 255)), A: 255}
}

// hue is the hue of a text in degrees: the hash of docs/design/settings-projects-plugins.html (pIcon), which folds the first UTF-16 code
// unit of each code point of the text with the multiplier 31 modulo 360.
func hue(text string) int {
	h := 0
	for _, r := range text {
		// platform unit: the hue of the design (`pIcon`) folds the first UTF-16 code unit of each code point, as JavaScript reads a string.
		unit := r
		if r >= 0x10000 {
			unit = 0xD800 + ((r - 0x10000) >> 10)
		}
		h = (h*31 + int(unit)) % 360
	}
	return h
}
