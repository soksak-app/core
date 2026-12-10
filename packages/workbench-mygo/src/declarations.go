package workbench

import (
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"math"
	"slices"
	"strconv"
	"strings"
	"sync"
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
	// Icons are the declared icons by name: the SVG elements, the box of their coordinates and their shape (F1987-6.9).
	Icons map[string]DeclaredIcon
	// IconStrokes are the named stroke widths of iconStrokes of workbench.json: a place that draws an icon picks one by name, since the
	// width of its lines depends on the size at which the place draws the icon (F1987-6.9).
	IconStrokes map[string]string
	// CardTools are the names of the card tools and the reasons of their refusals (docs/spec/example-model.md#card-tools).
	CardTools map[string]string
	// ActivityNames are the names of the activities, which their icons carry (docs/spec/activity.md#drawing).
	ActivityNames map[string]string
	// surface holds the entries of surfaceNames under the keys of the declaration file, and params the parameter schema of each
	// command.
	surface map[string][]map[string]any
	params  map[string]json.RawMessage
	// inert holds the commands whose declaration carries inert, which a window refuses while it shows a dialog
	// (docs/spec/plugins.md#dialogs).
	inert  map[string]bool
	many   map[string]bool
	chrome map[string]string
	plain  map[string]string
	themes []CatalogTheme
	// ThemeTokens are the names of the theme tokens that core sends to every page and view, themeTokens of workbench.json
	// (docs/spec/settings.md#theme-tokens).
	ThemeTokens []string
	// Scale holds the rules of the scale of workbench.json (docs/spec/host-parity.md#the-scale).
	Scale ScaleRules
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
	// The accent dot of a head is cardHeadDot of the components spec, of the step u-3.
	dot, err := metric("u-3")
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

// IconStroke returns the declared stroke width name of iconStrokes as it is declared, which a place writes as the stroke-width of an
// icon. A draw reads a stroke that the build declares, so a name that it does not hold is refused.
func (d *Declarations) IconStroke(name string) string {
	value, ok := d.IconStrokes[name]
	if !ok {
		panic(fmt.Sprintf("the icon stroke %s is not declared", name))
	}
	return value
}

// WithIconStroke returns a copy of the declarations whose stroke width name of iconStrokes is value, as a build whose workbench.json
// declares that value reads it.
func (d *Declarations) WithIconStroke(name, value string) *Declarations {
	out := *d
	out.IconStrokes = maps.Clone(d.IconStrokes)
	out.IconStrokes[name] = value
	return &out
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

// Gutter is the whole gap between two cards, twice the half gap, --gutter of the page (F1987-61.04).
func (p Palette) Gutter() float32 { return 2 * p.HalfGap() }

// BwBack is the border width back, the margin by which a card stands over the line of the card before it, --bw-back of the page.
func (p Palette) BwBack() float32 { return -p.BorderWidth }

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

// shapeNumber is the number of a shape value of a theme, which holds a length in points with the unit px.
func shapeNumber(theme CatalogTheme, name string) (float64, error) {
	number, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape[name], "px"), 32)
	if err != nil {
		return 0, fmt.Errorf("theme %s: shape %s: %w", theme.Name, name, err)
	}
	return number, nil
}

// DeclaredIcon is a declared icon of workbench.json: its SVG elements, the box of their coordinates and its shape, which belong to the
// coordinates of the icon and not to a place that draws it (F1987-6.9).
type DeclaredIcon struct {
	// SVG holds the SVG elements of the icon.
	SVG string `json:"svg"`
	// Box is the view box of the coordinates of the elements, four numbers.
	Box string `json:"box"`
	// Shape is how the elements are drawn: one of IconShapes.
	Shape string `json:"shape"`
}

// IconShapes are the shapes of a declared icon: lines stroked in the current color, a figure filled in the current color, or an image
// of its own colors.
var IconShapes = []string{"stroke", "fill", "image"}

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
		Icons       map[string]DeclaredIcon `json:"icons"`
		IconStrokes map[string]string       `json:"iconStrokes"`
		CardTools   map[string]string       `json:"cardTools"`
		Activities  map[string]string       `json:"activities"`
		Chrome      map[string]string       `json:"chrome"`
		Plain       map[string]string       `json:"plainControls"`
		Themes      []CatalogTheme          `json:"themes"`
		ThemeTokens []string                `json:"themeTokens"`
		Scale       ScaleRules              `json:"scale"`
	}
	if err := json.Unmarshal(workbenchFile, &values); err != nil {
		return nil, fmt.Errorf("workbench.json: %w", err)
	}
	// Each declared icon holds its elements, a box of four numbers and one of the shapes; another declaration is refused.
	icons := values.Icons
	for name, icon := range icons {
		if icon.SVG == "" || len(strings.Fields(icon.Box)) != 4 || !slices.Contains(IconShapes, icon.Shape) {
			return nil, fmt.Errorf("workbench.json: the icon %s is no svg, box of four numbers and shape of %s", name, strings.Join(IconShapes, ", "))
		}
		for _, number := range strings.Fields(icon.Box) {
			if _, err := strconv.ParseFloat(number, 64); err != nil {
				return nil, fmt.Errorf("workbench.json: the box %q of the icon %s: %w", icon.Box, name, err)
			}
		}
	}
	// Each named stroke of an icon is a positive number; another declaration is refused.
	if len(values.IconStrokes) == 0 {
		return nil, fmt.Errorf("workbench.json declares no iconStrokes")
	}
	for name, stroke := range values.IconStrokes {
		if number, err := strconv.ParseFloat(stroke, 64); err != nil || number <= 0 {
			return nil, fmt.Errorf("workbench.json: the icon stroke %s is %q, not a positive number", name, stroke)
		}
	}
	if values.Scale.Unit <= 0 || len(values.Scale.Space) == 0 || len(values.Scale.Text.Steps) == 0 {
		return nil, fmt.Errorf("workbench.json: scale declares no unit, space or text step")
	}
	if err := values.Scale.Check(); err != nil {
		return nil, err
	}
	// A space step of the scale does not follow the text size or the radius, so a reader of a chrome length reads it by its name
	// (docs/spec/host-parity.md#the-scale).
	for _, k := range values.Scale.Space {
		values.Chrome[fmt.Sprintf("u-%d", k)] = strconv.FormatFloat(float64(k)*values.Scale.Unit, 'f', -1, 64) + "px"
	}
	// A mix step and an alpha step do not follow the text size or the radius either: a mix is a percent and an alpha a share of one, so a
	// reader of a chrome share reads a mix by its name and a reader of a chrome number an alpha by its name.
	for at, value := range values.Scale.Mix {
		values.Chrome[fmt.Sprintf("mix-%d", at+1)] = strconv.FormatFloat(value, 'f', -1, 64) + "%"
	}
	for at, value := range values.Scale.Alpha {
		values.Chrome[fmt.Sprintf("alpha-%d", at+1)] = strconv.FormatFloat(value, 'f', -1, 64)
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
		if values.Activities[activity] == "" || icons["activity-"+activity].SVG == "" {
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
	inert := map[string]bool{}
	for _, entry := range exposes["commands"] {
		if entry["inert"] == true {
			inert[entry["name"].(string)] = true
		}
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
			// The elements of modal frames and layer heads are entries of the view document too.
			if name := entry["name"].(string); surfaceNames[name] || (key == "element" && frameElements[name]) {
				surface[key] = append(surface[key], entry)
			}
		}
	}
	return &Declarations{
		Statuses: names(exposes["status"]), Commands: names(exposes["commands"]), Elements: names(exposes["element"]),
		Icons: icons, IconStrokes: values.IconStrokes, CardTools: values.CardTools, ActivityNames: values.Activities, Shortcuts: shortcuts.Shortcuts, surface: surface, params: params, inert: inert, many: many, chrome: values.Chrome, plain: values.Plain, themes: values.Themes, ThemeTokens: values.ThemeTokens, Scale: values.Scale,
	}, nil
}

// Inert tells whether the declaration of the command name carries inert: its effect lands on the workbench behind an open dialog, so
// a window refuses its run while it shows a dialog (docs/spec/plugins.md#dialogs).
func (d *Declarations) Inert(name string) bool { return d.inert[name] }

// HeldByView tells whether a declared name of kind ("status", "command" or "element") is registered by the document of a view and not by
// the workbench: the core entries of a surface document, and the elements of modal frames and layer heads.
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
