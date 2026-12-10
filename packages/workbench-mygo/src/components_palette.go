// The palette of the components of the mygo workbench: the colors and the shape of a theme in one mode, the colors of a group card,
// the text color on the accent, and the color mixes that the components draw with (docs/spec/settings.md#theme).
package workbench

import (
	"fmt"
	"math"

	"github.com/egoist/mygo/ui"
)

// Palette is the colors and the shape of a theme in one mode.
type Palette struct {
	Bg, Card, Fg, Muted, Edge, Rule, Rail, Focus, No, Fail ui.Color
	// Bg0 and Bg1 are the surfaces bg0 and bg1 of the theme, the preview container and the preview card (docs/design/settings-projects-plugins.html, .c-pv and .card).
	Bg0, Bg1 ui.Color
	// Bg4 is the surface token bg4 of the theme: the fill of a chip and of a chip group, of a hovered button and of a hovered theme swatch
	// (.c-chip, .c-btn:hover); Line2 is the border token line2 of a chip group (docs/spec/settings.md#theme).
	Bg4, Line2 ui.Color
	// Bg2 is the surface of the status bar, the token bg2 of the theme (docs/design/settings-projects-plugins.html, .sbar).
	Bg2 ui.Color
	// Line is the top border of the status bar, the token line of the theme (docs/design/settings-projects-plugins.html, .sbar).
	Line ui.Color
	// Fg3 is the text color of the help text of a set card, the token fg3 of the theme (docs/spec/settings.md#theme).
	Fg3 ui.Color
	// Fg2 is the text color of the key chips of the project home, the token fg2 of the theme (docs/design/settings-projects-plugins.html, .ln-foot kbd).
	Fg2 ui.Color
	// Ok and Warn are the status tokens of the success and warning notices, read from the mode of the theme (docs/spec/settings.md#theme).
	Ok, Warn ui.Color
	// AccFg is the text color on the accent Rail, AccentForeground of Rail (docs/spec/settings.md#controls).
	AccFg ui.Color
	// AccSoft is the background of the order badge of a window sidebar head, the token acc-soft of the theme (docs/spec/settings.md#theme).
	AccSoft ui.Color
	// Fg2Inv is the inverted secondary foreground, the token fg2-inv of the theme: the secondary text on an inverted surface that fg fills,
	// as the close control of the line form of a toast (docs/spec/settings.md#theme).
	Fg2Inv ui.Color
	// Member0 to Member5 are the member palette, the tokens member-0 to member-5 of the theme: the fill of a Card of a member color
	// (docs/spec/spec-renderer.md#generic-kinds).
	Member0, Member1, Member2, Member3, Member4, Member5 ui.Color
	// Gap is the gap setting: the full distance between two adjacent cards, 0 for the seam (docs/spec/settings.md#values).
	Radius, Gap, BorderWidth float32
}

// GroupLook is the colors of a group card (docs/spec/groups.md#drawing): Head is its header, Line the line under its header, Body the
// area inside its frame around its members and Frame the line of its frame.
type GroupLook struct {
	Head, Line, Body, Frame ui.Color
}

// GroupLook is the colors of a group card whose members stand on level with the chrome value group-fill-fade (fade), groupLook of
// packages/workbench/group-look.js (docs/spec/cases/group-look.json): the header is card, as the head of a content card; the line under
// it is edge with a gap and rule at the seam, as under the head of a content card; the body is bg mixed into card by fade to the power
// of level, each channel rounded, so each nesting level stands one step nearer to card; the frame is rail for a group that a plugin owns
// (owned) and edge otherwise, so an owned group stands apart from a group of the person.
func (p Palette) GroupLook(level int, fade float64, owned bool) GroupLook {
	share := math.Pow(fade, float64(level))
	blend := func(a, b uint8) uint8 { return uint8(math.Round(float64(a)*share + float64(b)*(1-share))) }
	body := ui.Color{R: blend(p.Bg.R, p.Card.R), G: blend(p.Bg.G, p.Card.G), B: blend(p.Bg.B, p.Card.B), A: 255}
	line := p.Edge
	if p.Seam() {
		line = p.Rule
	}
	frame := p.Edge
	if owned {
		frame = p.Rail
	}
	return GroupLook{Head: p.Card, Line: line, Body: body, Frame: frame}
}

// PaletteOf is the one palette builder of mygo: the palette of theme in the color scheme dark or light, with the radius and the gap
// of the settings, and the line width of the theme shape (docs/spec/settings.md#theme). A token that the theme of the scheme does not
// declare fails the palette, and the error names the token, the theme and the scheme.
func (d *Declarations) PaletteOf(theme CatalogTheme, scheme string, radius, gap float64) (Palette, error) {
	colors := theme.Dark
	switch scheme {
	case "dark":
	case "light":
		colors = theme.Light
	default:
		return Palette{}, fmt.Errorf("the color scheme %q is neither dark nor light", scheme)
	}
	var failed error
	color := func(key string) ui.Color {
		text, ok := colors[key]
		if !ok {
			failed = fmt.Errorf("theme %s has no color %s in %s mode", theme.Name, key, scheme)
			return ui.Color{}
		}
		return ui.Hex(text)
	}
	border, err := shapeNumber(theme, "bw")
	if err != nil {
		return Palette{}, err
	}
	palette := Palette{Bg0: color("bg0"), Bg1: color("bg1"), Bg: color("bg"), Card: color("card"), Fg: color("fg"), Muted: color("muted"), Edge: color("edge"), Rule: color("rule"), Bg2: color("bg2"), Line: color("line"), Bg4: color("bg4"), Line2: color("line2"), Fg3: color("fg3"), Fg2: color("fg2"),
		Rail: color("rail"), AccFg: d.AccentForeground(color("rail")), AccSoft: color("acc-soft"), Fg2Inv: color("fg2-inv"),
		Member0: color("member-0"), Member1: color("member-1"), Member2: color("member-2"), Member3: color("member-3"), Member4: color("member-4"), Member5: color("member-5"), Focus: color("focus"), No: color("no"), Fail: color("fail"), Ok: color("ok"),
		Warn: color("warn"), Radius: float32(radius), Gap: float32(gap), BorderWidth: float32(border)}
	if failed != nil {
		return Palette{}, failed
	}
	return palette, nil
}

// AccentForeground is the text color on the accent (docs/spec/settings.md#controls): the chrome value acc-fg-on-light when the WCAG
// relative luminance of the accent is above the chrome number acc-fg-threshold, else acc-fg-on-dark, accentForeground of
// packages/workbench/accent-foreground.js (docs/spec/cases/accent-foreground.json). The module has no color library, and the luminance
// is the formula of the WCAG definition, with the linear part of a channel up to 0.03928, as the settings design computes it.
func (d *Declarations) AccentForeground(accent ui.Color) ui.Color {
	linear := func(channel uint8) float64 {
		value := float64(channel) / 255
		if value <= 0.03928 {
			return value / 12.92
		}
		return math.Pow((value+0.055)/1.055, 2.4)
	}
	if 0.2126*linear(accent.R)+0.7152*linear(accent.G)+0.0722*linear(accent.B) > d.ChromeNumber("acc-fg-threshold", "") {
		return ui.Hex(d.ChromeValue("acc-fg-on-light"))
	}
	return ui.Hex(d.ChromeValue("acc-fg-on-dark"))
}

// faded is color at share of its opacity, as color-mix with transparent.
func faded(color ui.Color, share float32) ui.Color {
	color.A = uint8(math.Round(float64(color.A) * float64(share)))
	return color
}

// colorOr is drawn when the caller gave the color given, the zero color when it gave none, and fallback otherwise: the default of a
// color parameter replaces the whole color that reads it (F1987-34.29).
func colorOr(given, drawn, fallback ui.Color) ui.Color {
	if given == (ui.Color{}) {
		return fallback
	}
	return drawn
}

// mixed is a color with share of color and the rest of base, as color-mix in srgb.
func mixed(color, base ui.Color, share float32) ui.Color {
	blend := func(a, b uint8) uint8 {
		return uint8(math.Round(float64(a)*float64(share) + float64(b)*float64(1-share)))
	}
	return ui.Color{R: blend(color.R, base.R), G: blend(color.G, base.G), B: blend(color.B, base.B), A: blend(color.A, base.A)}
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}

// AccentForegroundText is AccentForeground of the accent whose hex text is accent, as the hex text #rrggbb that a page style takes.
func (d *Declarations) AccentForegroundText(accent string) string {
	color := d.AccentForeground(ui.Hex(accent))
	return fmt.Sprintf("#%02x%02x%02x", color.R, color.G, color.B)
}

// stepMix is color-mix in srgb of color at the percent of the mix step name of steps with base, as the page draws a color of a mix step.
func stepMix(steps map[string]float64, color ui.Color, name string, base ui.Color) ui.Color {
	share, ok := steps[name]
	if !ok {
		panic(fmt.Sprintf("the scale has no step %s", name))
	}
	return mixed(color, base, float32(share/100))
}

// stepAlpha is color at the opacity of the alpha step name of steps, as the page draws a color of an alpha step.
func stepAlpha(steps map[string]float64, color ui.Color, name string) ui.Color {
	share, ok := steps[name]
	if !ok {
		panic(fmt.Sprintf("the scale has no step %s", name))
	}
	return faded(color, float32(share))
}

// mix returns color mixed with base at the mix step name of the scale.
func (s *Shell) mix(color ui.Color, name string, base ui.Color) ui.Color {
	return stepMix(s.steps(), color, name, base)
}

// alpha returns color at the alpha step name of the scale.
func (s *Shell) alpha(color ui.Color, name string) ui.Color {
	return stepAlpha(s.steps(), color, name)
}

// SeamColor is seam while the cards share one line, and color with a gap, the color of a line that a generated component names for
// the seam (F1987-32.10).
func (p Palette) SeamColor(color, seam ui.Color) ui.Color {
	if p.Seam() {
		return seam
	}
	return color
}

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

// projectTint is the tint of the tab of a project from its color, the zero color when the project has none, which the tab reads as
// its default (colorOr).
func projectTint(hex string) ui.Color {
	if hex == "" {
		return ui.Color{}
	}
	return ui.Hex(hex)
}
