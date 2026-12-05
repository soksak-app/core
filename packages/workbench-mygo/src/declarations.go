package workbench

import (
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"math"
	"strconv"
	"strings"
	"sync"

	"github.com/egoist/mygo/ui"
)

// The copies of the declarations of packages/workbench, which make check-exposure holds equal to their source
// (docs/spec/hosts.md#workbench).
var (
	//go:embed exposure.json
	exposureFile []byte
	//go:embed shortcuts.json
	shortcutsFile []byte
	//go:embed workbench.json
	workbenchFile []byte
)

// Shortcut is one row of the shortcut table.
type Shortcut struct {
	Key     string `json:"key"`
	Owner   string `json:"owner"`
	Command string `json:"command"`
	Menu    string `json:"menu"`
	When    string `json:"when"`
	// Params are the parameters that the command of a workbench row gets, or nil.
	Params map[string]any `json:"params"`
}

// Declarations are the names and the values that the workbench reads from its declaration copies.
type Declarations struct {
	// Statuses, Commands and Elements are the declared statuses, commands and element names.
	Statuses, Commands, Elements map[string]bool
	// Shortcuts is the shortcut table.
	Shortcuts []Shortcut
	// Icons are the SVG elements of the icons of a card head.
	Icons map[string]string
	// CardTools are the names of the card tools and the reasons of their refusals (docs/spec/example-model.md#card-tools).
	CardTools map[string]string
	// ActivityNames are the names of the activities, which their icons carry (docs/spec/activity.md#drawing).
	ActivityNames map[string]string
	// surface holds the entries of surfaceNames under the keys of the declaration file, and params the parameter schema of each
	// command.
	surface map[string][]map[string]any
	params  map[string]json.RawMessage
	many    map[string]bool
	chrome  map[string]string
	plain   map[string]string
	themes  []CatalogTheme
	// ThemeTokens are the names of the theme tokens that core sends to every page and view, themeTokens of workbench.json
	// (docs/spec/settings.md#theme-tokens).
	ThemeTokens []string
}

// CardMinimumWidth is the smallest width of a content card, derived from the declared chrome metrics and the widest declared theme border
// (docs/spec/groups.md#minimum-size): the two borders, the two head paddings, the lead (the accent dot, the head gap after it and the leading
// ham button), the two head gaps, the ⋯ button and the title grab width. The web workbench derives the same value in head-fit.js, from the same declaration.
func (d *Declarations) CardMinimumWidth() (float64, error) {
	metric := func(name string) (float64, error) {
		value, ok := d.Metric(name)
		if !ok {
			return 0, fmt.Errorf("chrome metric %s is not a length", name)
		}
		return value, nil
	}
	button, err := metric("card-button")
	if err != nil {
		return 0, err
	}
	gap, err := metric("card-head-gap")
	if err != nil {
		return 0, err
	}
	pad, err := metric("card-head-pad")
	if err != nil {
		return 0, err
	}
	grab, err := metric("tab-grab-w")
	if err != nil {
		return 0, err
	}
	dot, err := metric("card-head-dot")
	if err != nil {
		return 0, err
	}
	if len(d.themes) == 0 {
		return 0, errors.New("workbench.json declares no theme")
	}
	border := 0.0
	for _, theme := range d.themes {
		width, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape["bw"], "px"), 64)
		if err != nil {
			return 0, fmt.Errorf("theme %s declares no border width in px: %w", theme.Name, err)
		}
		border = math.Max(border, width)
	}
	return 2*border + 2*pad + dot + gap + button + 2*gap + button + grab, nil
}

// Metric returns the chrome metric name as a number of points or a ratio, and false when the metric does not exist or holds
// another unit.
func (d *Declarations) Metric(name string) (float64, bool) {
	value, ok := d.chrome[name]
	if !ok {
		return 0, false
	}
	number, err := strconv.ParseFloat(strings.TrimSuffix(value, "px"), 64)
	return number, err == nil
}

// Fraction returns the chrome metric name as a percentage of the box it is laid in, as a fraction: 30% is 0.3. It returns false when the
// metric does not exist or holds another form.
func (d *Declarations) Fraction(name string) (float64, bool) {
	value, ok := d.chrome[name]
	if !ok || !strings.HasSuffix(value, "%") {
		return 0, false
	}
	number, err := strconv.ParseFloat(strings.TrimSuffix(value, "%"), 64)
	return number / 100, err == nil
}

// Box returns the chrome metric name as a CSS box of one to four lengths in points, in the order top, right, bottom and left, and
// false when the metric does not exist or holds another form.
func (d *Declarations) Box(name string) ([4]float64, bool) {
	var box [4]float64
	value, ok := d.chrome[name]
	if !ok {
		return box, false
	}
	parts := strings.Fields(value)
	if len(parts) == 0 || len(parts) > 4 {
		return box, false
	}
	for i, part := range parts {
		number, err := strconv.ParseFloat(strings.TrimSuffix(part, "px"), 64)
		if err != nil {
			return box, false
		}
		box[i] = number
	}
	switch len(parts) {
	case 1:
		box[1], box[2], box[3] = box[0], box[0], box[0]
	case 2:
		box[2], box[3] = box[0], box[1]
	case 3:
		box[3] = box[1]
	}
	return box, true
}

// PlainControl returns the value name of the look of a control that the page takes from its browser, which no stylesheet declares.
func (d *Declarations) PlainControl(name string) string { return d.plain[name] }

// ChromeValue returns the chrome value name as it is declared. A draw reads a value that the build declares, so a name that it does
// not hold is refused, as an element name that is not declared is refused.
func (d *Declarations) ChromeValue(name string) string {
	value, ok := d.chrome[name]
	if !ok {
		panic(fmt.Sprintf("the chrome value %s is not declared", name))
	}
	return value
}

// WithChrome returns a copy of the declarations whose chrome value name is value, as a build whose workbench.json declares that value
// reads it.
func (d *Declarations) WithChrome(name, value string) *Declarations {
	out := *d
	out.chrome = maps.Clone(d.chrome)
	out.chrome[name] = value
	return &out
}

// ChromeNumber returns the number of the chrome value name, which holds the unit or no unit.
func (d *Declarations) ChromeNumber(name, unit string) float64 {
	return declaredNumber("chrome", name, d.ChromeValue(name), unit)
}

// PlainNumber returns the number of the plain control value name, which holds the unit or no unit.
func (d *Declarations) PlainNumber(name, unit string) float64 {
	value, ok := d.plain[name]
	if !ok {
		panic(fmt.Sprintf("the plain control value %s is not declared", name))
	}
	return declaredNumber("plain control", name, value, unit)
}

// declaredNumber is the number of a declared value, which the build states, so a value of another form is refused.
func declaredNumber(kind, name, value, unit string) float64 {
	number, err := strconv.ParseFloat(strings.TrimSuffix(value, unit), 64)
	if err != nil {
		panic(fmt.Sprintf("the %s value %s is %q, not a number of %s", kind, name, value, unit))
	}
	return number
}

// Share returns the chrome metric name, which is a percentage, as a ratio, and false when the metric does not exist or holds another
// unit.
func (d *Declarations) Share(name string) (float64, bool) {
	value, ok := strings.CutSuffix(d.chrome[name], "%")
	if !ok {
		return 0, false
	}
	number, err := strconv.ParseFloat(value, 64)
	return number / 100, err == nil
}

// Seconds returns the chrome metric name, which is a time in seconds, and false when the metric does not exist or holds another unit.
func (d *Declarations) Seconds(name string) (float64, bool) {
	value, ok := strings.CutSuffix(d.chrome[name], "s")
	if !ok {
		return 0, false
	}
	number, err := strconv.ParseFloat(value, 64)
	return number, err == nil
}

// HeightMetric returns the chrome metric name, which is a share of the window height in vh, as a ratio, and false when the metric does
// not exist or holds another unit.
func (d *Declarations) HeightMetric(name string) (float64, bool) {
	value, ok := strings.CutSuffix(d.chrome[name], "vh")
	if !ok {
		return 0, false
	}
	number, err := strconv.ParseFloat(value, 64)
	return number / 100, err == nil
}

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
	// Gap is the gap setting: the full distance between two adjacent cards, 0 for the seam (docs/spec/settings.md#values).
	Radius, Gap, BorderWidth float32
}

// GroupLook is the colors of a group card (docs/spec/groups.md#drawing): Head is its header, Line the line under its header and Body the
// area inside its frame around its members.
type GroupLook struct {
	Head, Line, Body ui.Color
}

// GroupLook is the colors of a group card whose members stand on level with the chrome value group-fill-fade (fade), groupLook of
// packages/workbench/group-look.js (docs/spec/cases/group-look.json): the header is card, as the head of a content card; the line under
// it is edge with a gap and rule at the seam, as under the head of a content card; the body is bg mixed into card by fade to the power
// of level, each channel rounded, so each nesting level stands one step nearer to card.
func (p Palette) GroupLook(level int, fade float64) GroupLook {
	share := math.Pow(fade, float64(level))
	blend := func(a, b uint8) uint8 { return uint8(math.Round(float64(a)*share + float64(b)*(1-share))) }
	body := ui.Color{R: blend(p.Bg.R, p.Card.R), G: blend(p.Bg.G, p.Card.G), B: blend(p.Bg.B, p.Card.B), A: 255}
	line := p.Edge
	if p.Seam() {
		line = p.Rule
	}
	return GroupLook{Head: p.Card, Line: line, Body: body}
}

// Seam is whether the cards share one line: the gap is 0 (seam of packages/workbench/settings.js).
func (p Palette) Seam() bool { return p.Gap == 0 }

// HalfGap is half the distance between two adjacent cards, halfGap of packages/workbench/settings.js: at the seam it is half the border
// width, so the cards stand one line apart and that line is the border that they share.
func (p Palette) HalfGap() float32 {
	if p.Seam() {
		return p.BorderWidth / 2
	}
	return p.Gap / 2
}

// PlaneGap is the gap of the plane: the gap setting, or the border width at the seam.
func (p Palette) PlaneGap() float64 { return float64(2 * p.HalfGap()) }

// StagePad is the margin between the plane and the edge of the stage, stagePad of packages/workbench/settings.js: half the gap, and 0
// at the seam.
func (p Palette) StagePad() float32 {
	if p.Seam() {
		return 0
	}
	return p.HalfGap()
}

// CardBorder is the border width of a card: none at the seam, where the line between two cards is the line of the plane.
func (p Palette) CardBorder() float32 {
	if p.Seam() {
		return 0
	}
	return p.BorderWidth
}

// CardRadius is the corner radius of a card: square at the seam (cardRadius of packages/workbench/settings.js).
func (p Palette) CardRadius() float32 {
	if p.Seam() {
		return 0
	}
	return p.Radius
}

// DefaultPalette is the palette of the first theme of the declaration in dark mode, with the radius and the gap of its shape.
func (d *Declarations) DefaultPalette() (Palette, error) {
	if len(d.themes) == 0 {
		return Palette{}, errors.New("workbench.json declares no theme")
	}
	theme := d.themes[0]
	radius, err := shapeNumber(theme, "r")
	if err != nil {
		return Palette{}, err
	}
	gap, err := shapeNumber(theme, "gap")
	if err != nil {
		return Palette{}, err
	}
	return d.PaletteOf(theme, "dark", radius, gap)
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
		Rail: color("rail"), AccFg: d.AccentForeground(color("rail")), AccSoft: color("acc-soft"), Focus: color("focus"), No: color("no"), Fail: color("fail"), Ok: color("ok"),
		Warn: color("warn"), Radius: float32(radius), Gap: float32(gap), BorderWidth: float32(border)}
	if failed != nil {
		return Palette{}, failed
	}
	return palette, nil
}

// shapeNumber is the number of a shape value of a theme, which holds a length in points with the unit px.
func shapeNumber(theme CatalogTheme, name string) (float64, error) {
	number, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape[name], "px"), 32)
	if err != nil {
		return 0, fmt.Errorf("theme %s: shape %s: %w", theme.Name, name, err)
	}
	return number, nil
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

// Declared returns the declarations of the embedded copies.
var Declared = sync.OnceValues(ReadDeclarations)

// ReadDeclarations reads the embedded copies. It keeps what the workbench reads while it runs, and readExposures reads the
// rest when a request asks for it.
func ReadDeclarations() (*Declarations, error) {
	exposes, err := readExposures()
	if err != nil {
		return nil, err
	}
	var shortcuts struct {
		Shortcuts []Shortcut `json:"shortcuts"`
	}
	if err := json.Unmarshal(shortcutsFile, &shortcuts); err != nil {
		return nil, fmt.Errorf("shortcuts.json: %w", err)
	}
	var values struct {
		Icons       map[string]string `json:"icons"`
		CardTools   map[string]string `json:"cardTools"`
		Activities  map[string]string `json:"activities"`
		Chrome      map[string]string `json:"chrome"`
		Plain       map[string]string `json:"plainControls"`
		Themes      []CatalogTheme    `json:"themes"`
		ThemeTokens []string          `json:"themeTokens"`
	}
	if err := json.Unmarshal(workbenchFile, &values); err != nil {
		return nil, fmt.Errorf("workbench.json: %w", err)
	}
	if len(values.ThemeTokens) == 0 {
		return nil, fmt.Errorf("workbench.json: themeTokens lists no theme token")
	}
	for _, key := range []string{"add", "empty", "split-x", "split-y", "fullscreen", "restore", "close", "close-refused", "layout-held"} {
		if values.CardTools[key] == "" {
			return nil, fmt.Errorf("workbench.json: cardTools declares no %s", key)
		}
	}
	for _, activity := range Activities {
		if values.Activities[activity] == "" || values.Icons["activity-"+activity] == "" {
			return nil, fmt.Errorf("workbench.json: activities or icons declare no %s", activity)
		}
	}
	names := func(entries []map[string]any) map[string]bool {
		set := make(map[string]bool, len(entries))
		for _, entry := range entries {
			set[entry["name"].(string)] = true
		}
		return set
	}
	// A schema is kept as its JSON text, which the check of the parameters of a request decodes (host.CommandParamsRefusal).
	params := make(map[string]json.RawMessage, len(exposes["commands"]))
	for _, entry := range exposes["commands"] {
		text, err := json.Marshal(entry["params"])
		if err != nil {
			return nil, fmt.Errorf("exposure.json: params of %v: %w", entry["name"], err)
		}
		params[entry["name"].(string)] = text
	}
	many := map[string]bool{}
	for _, entry := range exposes["element"] {
		many[entry["name"].(string)] = entry["many"] == true
	}
	surface := map[string][]map[string]any{}
	for key, entries := range exposes {
		for _, entry := range entries {
			// The elements of the frame of a modal are entries of the document of the view of the modal too.
			if name := entry["name"].(string); surfaceNames[name] || (key == "element" && frameElements[name]) {
				surface[key] = append(surface[key], entry)
			}
		}
	}
	return &Declarations{
		Statuses: names(exposes["status"]), Commands: names(exposes["commands"]), Elements: names(exposes["element"]),
		Icons: values.Icons, CardTools: values.CardTools, ActivityNames: values.Activities, Shortcuts: shortcuts.Shortcuts, surface: surface, params: params, many: many, chrome: values.Chrome, plain: values.Plain, themes: values.Themes, ThemeTokens: values.ThemeTokens,
	}, nil
}

// HeldByView tells whether a declared name of kind ("status", "command" or "element") is registered by the document of a view and not by
// the workbench: the core entries of a surface document, and the elements of the frame of a modal.
func (d *Declarations) HeldByView(kind, name string) bool {
	return registeredBySurface(kind, name) && ownerOf(name) == "core"
}

// readExposures reads the declarations under the keys of the declaration file.
func readExposures() (map[string][]map[string]any, error) {
	var exposure struct {
		Exposes map[string][]map[string]any `json:"exposes"`
	}
	if err := json.Unmarshal(exposureFile, &exposure); err != nil {
		return nil, fmt.Errorf("exposure.json: %w", err)
	}
	return exposure.Exposes, nil
}
