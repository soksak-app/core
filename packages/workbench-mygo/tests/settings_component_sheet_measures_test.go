package workbench_test

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"sort"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// sheetDrawn is the drawn component sheet page: the element tree of the mygo settings tab on the page of the component sheet fixture at
// the window of the sheet condition, 1200×800 (docs/spec/cases/form-components-sheet.json).
type sheetDrawn struct {
	t    *testing.T
	tree []ui.ElementNode
	// inked scrolls the pane until the text element of the stepper shows, and returns its drawn box and whether a point x, y of the page
	// holds the muted color of a unit text.
	inked func(name, item, text string) (ui.ElementNode, func(x, y float32) bool)
}

// node is the exposed element name of item, or a failure that names it.
func (d sheetDrawn) node(name, item string) (ui.ElementNode, error) {
	node, ok := exposedNode(d.tree, name, item)
	if !ok {
		return ui.ElementNode{}, fmt.Errorf("no element %s %s", name, item)
	}
	return node, nil
}

// child is the child of parent whose text is text.
func sheetChild(parent ui.ElementNode, text string) (ui.ElementNode, error) {
	for _, each := range parent.Children {
		if each.Text == text {
			return each, nil
		}
	}
	return ui.ElementNode{}, fmt.Errorf("%v has no child %q", parent.Key, text)
}

// sheetReader reads one measure of the sheet from the drawn page; a border of the box sits between the box edge and its padding.
type sheetReader func(d sheetDrawn) (float32, error)

// read is the reader of one property of one exposed element.
func sheetRead(name, item string, value func(ui.ElementNode) float32) sheetReader {
	return func(d sheetDrawn) (float32, error) {
		node, err := d.node(name, item)
		if err != nil {
			return 0, err
		}
		return value(node), nil
	}
}

var (
	drawnHeight   = func(n ui.ElementNode) float32 { return n.Bounds.H }
	drawnWidth    = func(n ui.ElementNode) float32 { return n.Bounds.W }
	drawnFontSize = func(n ui.ElementNode) float32 { return n.FontSize }
	drawnRadius   = func(n ui.ElementNode) float32 { return n.Radius[0] }
)

// The readers of the measures that the element tree of the drawn sheet holds, by component and measure name.
var sheetReaders = map[string]sheetReader{
	"Button height":    sheetRead("core.settings-tab.button", "", drawnHeight),
	"Button font-size": sheetRead("core.settings-tab.button", "", drawnFontSize),
	"Button radius":    sheetRead("core.settings-tab.button", "", drawnRadius),
	"Toggle width":     sheetRead("core.settings-tab.set", "componentsheet.toggle", drawnWidth),
	"Toggle height":    sheetRead("core.settings-tab.set", "componentsheet.toggle", drawnHeight),
	"Toggle radius":    sheetRead("core.settings-tab.set", "componentsheet.toggle", drawnRadius),
	"Segmented height": sheetRead("core.settings-tab.segmented", "componentsheet.mode", drawnHeight),
	"Segmented radius": sheetRead("core.settings-tab.segmented", "componentsheet.mode", drawnRadius),
	"Segmented padding": func(d sheetDrawn) (float32, error) {
		box, err := d.node("core.settings-tab.segmented", "componentsheet.mode")
		if err != nil {
			return 0, err
		}
		first, err := d.node("core.settings-tab.choice", "componentsheet.mode:turn")
		return first.Bounds.X - box.Bounds.X - 1, err
	},
	"Segmented gap": func(d sheetDrawn) (float32, error) {
		first, err := d.node("core.settings-tab.choice", "componentsheet.mode:turn")
		if err != nil {
			return 0, err
		}
		second, err := d.node("core.settings-tab.choice", "componentsheet.mode:parallel")
		return second.Bounds.X - first.Bounds.X - first.Bounds.W, err
	},
	"Segmented option-radius":    sheetRead("core.settings-tab.choice", "componentsheet.mode:turn", drawnRadius),
	"Segmented option-font-size": sheetRead("core.settings-tab.choice", "componentsheet.mode:turn", drawnFontSize),
	"Select height":              sheetRead("core.settings-tab.choice", "componentsheet.open", drawnHeight),
	"Select radius":              sheetRead("core.settings-tab.choice", "componentsheet.open", drawnRadius),
	"Select padding-left": func(d sheetDrawn) (float32, error) {
		box, err := d.node("core.settings-tab.choice", "componentsheet.open")
		if err != nil {
			return 0, err
		}
		value, err := d.node("core.settings-tab.select-value", "componentsheet.open")
		return value.Bounds.X - box.Bounds.X - 1, err
	},
	"Select font-size":      sheetRead("core.settings-tab.select-value", "componentsheet.open", drawnFontSize),
	"Text height":           sheetRead("core.settings-tab.text", "componentsheet.home", drawnHeight),
	"Text radius":           sheetRead("core.settings-tab.text", "componentsheet.home", drawnRadius),
	"Text font-size.mono":   sheetRead("core.settings-tab.text", "componentsheet.home", drawnFontSize),
	"Number height":         sheetRead("core.settings-tab.stepper", "componentsheet.close", drawnHeight),
	"Number radius":         sheetRead("core.settings-tab.stepper", "componentsheet.close", drawnRadius),
	"Number step-width":     sheetRead("core.settings-tab.step", "componentsheet.close:down", drawnWidth),
	"Number step-font-size": sheetRead("core.settings-tab.step", "componentsheet.close:down", drawnFontSize),
	"Number num-width":      sheetRead("core.settings-tab.number-value", "componentsheet.close", drawnWidth),
	"Number num-font-size":  sheetRead("core.settings-tab.number-value", "componentsheet.close", drawnFontSize),
	"Number unit-font-size": func(d sheetDrawn) (float32, error) {
		box, err := d.node("core.settings-tab.stepper", "componentsheet.close")
		if err != nil {
			return 0, err
		}
		unit, err := sheetChild(box, "초")
		return unit.FontSize, err
	},
	// The unit text is controlsStepUnitText of docs/spec/components/controls.json: one text element that holds its padding around the
	// drawn text (F1987-7.82). The left padding is the room from the start of the element to the first column that its text inks, and the
	// right padding the room of the element after the advance of the text, whose width the font gives.
	"Number unit-padding-left": func(d sheetDrawn) (float32, error) {
		unit, start, _ := d.stepUnit()
		return start - unit.Bounds.X, nil
	},
	"Number unit-padding-right": func(d sheetDrawn) (float32, error) {
		unit, start, width := d.stepUnit()
		return unit.Bounds.X + unit.Bounds.W - start - width, nil
	},
	"Slider gap": func(d sheetDrawn) (float32, error) {
		track, err := d.node("core.settings-tab.set", "componentsheet.gutter")
		if err != nil {
			return 0, err
		}
		box, err := d.node("core.settings-tab.number-box", "componentsheet.gutter")
		return box.Bounds.X - track.Bounds.X - track.Bounds.W, err
	},
	"Slider track-height":        sheetRead("core.settings-tab.set", "componentsheet.gutter", drawnHeight),
	"Slider value-box-width":     sheetRead("core.settings-tab.number-box", "componentsheet.gutter", drawnWidth),
	"Slider value-box-height":    sheetRead("core.settings-tab.number-box", "componentsheet.gutter", drawnHeight),
	"Slider value-box-font-size": sheetRead("core.settings-tab.number-value", "componentsheet.gutter", drawnFontSize),
	"Search height":              sheetRead("core.settings-tab.search-box", "componentsheet.search", drawnHeight),
	"Chip height":                sheetRead("core.settings-tab.value-chip", "dom", drawnHeight),
	"Chip radius":                sheetRead("core.settings-tab.value-chip", "dom", drawnRadius),
	"Chip padding-x": func(d sheetDrawn) (float32, error) {
		chip, err := d.node("core.settings-tab.value-chip", "dom")
		if err != nil {
			return 0, err
		}
		label, err := sheetChild(chip, "DOM")
		return label.Bounds.X - chip.Bounds.X - 1, err
	},
	"Chip font-size": func(d sheetDrawn) (float32, error) {
		chip, err := d.node("core.settings-tab.value-chip", "dom")
		if err != nil {
			return 0, err
		}
		label, err := sheetChild(chip, "DOM")
		return label.FontSize, err
	},
	"Theme card-radius": sheetRead("core.settings-tab.theme", "theme:midnight", drawnRadius),
	"Theme grid-gap": func(d sheetDrawn) (float32, error) {
		first, err := d.node("core.settings-tab.theme", "theme:midnight")
		if err != nil {
			return 0, err
		}
		second, err := d.node("core.settings-tab.theme", "theme:nord")
		return second.Bounds.X - first.Bounds.X - first.Bounds.W, err
	},
	// The name is the text element midnight inside the swatch, whose box takes the font size of the page.
	"Theme name-font-size": func(d sheetDrawn) (float32, error) {
		swatch, err := d.node("core.settings-tab.theme", "theme:midnight")
		if err != nil {
			return 0, err
		}
		name, err := sheetChild(swatch, "midnight")
		return name.FontSize, err
	},
	"Order row-height":       sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 { return row.Bounds.H }),
	"Order row-padding-left": sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 { return number.Bounds.X - row.Bounds.X }),
	"Order row-padding-right": sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 {
		return row.Bounds.X + row.Bounds.W - down.Bounds.X - down.Bounds.W
	}),
	"Order row-gap": sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 {
		return label.Bounds.X - number.Bounds.X - number.Bounds.W
	}),
	"Order row-font-size": sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 { return label.FontSize }),
	"Order number-width":  sheetOrderRow(func(row, number, label, down ui.ElementNode) float32 { return number.Bounds.W }),
	// The unit is the text element px inside the value box of the slider (controlsSliderUnit); the box and the row that hold it also
	// read as the text px, so the reader takes the text element of the box.
	"Slider unit-font-size": func(d sheetDrawn) (float32, error) {
		box, err := d.node("core.settings-tab.number-box", "componentsheet.gutter")
		if err != nil {
			return 0, err
		}
		unit, err := sheetChild(box, "px")
		return unit.FontSize, err
	},
	"Slider unit-inset-right": func(d sheetDrawn) (float32, error) {
		box, err := d.node("core.settings-tab.number-box", "componentsheet.gutter")
		if err != nil {
			return 0, err
		}
		unit, err := sheetChild(box, "px")
		// The design places the unit right:8px of the padding box of .c-num-box, inside its border of one point.
		return box.Bounds.X + box.Bounds.W - 1 - unit.Bounds.X - unit.Bounds.W, err
	},
}

// stepUnit is the drawn unit text of the stepper of the sheet, the start of its drawn text and the width that its font gives that text.
// The start is the first half point of the element whose column holds a point of the muted color, less the half point of the bearing of
// its first glyph.
func (d sheetDrawn) stepUnit() (ui.ElementNode, float32, float32) {
	unit, ink := d.inked("core.settings-tab.stepper", "componentsheet.close", "초")
	declared, err := workbench.Declared()
	if err != nil {
		d.t.Fatal(err)
	}
	var width float32
	ui.NewTester(func(c *ui.Context) {
		width, _ = c.MeasureText(0, ui.Span{Text: unit.Text, Font: declared.ChromeValue("ui-font"), Size: unit.FontSize})
	}, 100, 100).Frame()
	for x := unit.Bounds.X; x < unit.Bounds.X+unit.Bounds.W; x += .5 {
		for y := unit.Bounds.Y; y < unit.Bounds.Y+unit.Bounds.H; y += .5 {
			if ink(x, y) {
				return unit, x - .5, width
			}
		}
	}
	d.t.Fatalf("the unit %q draws no point at %+v", unit.Text, unit.Bounds)
	return unit, 0, width
}

// sheetOrderRow reads the first row of the Order of the sheet: the row, its number, its label and its down button.
func sheetOrderRow(value func(row, number, label, down ui.ElementNode) float32) sheetReader {
	return func(d sheetDrawn) (float32, error) {
		// The first row is the element core.settings-tab.order-row of the item 1, labelled by its side (controlsOrderRow).
		row, err := d.node("core.settings-tab.order-row", "1")
		if err != nil {
			return 0, fmt.Errorf("no first row of the order: %w", err)
		}
		number, err := sheetChild(row, "1")
		if err != nil {
			return 0, err
		}
		label, err := sheetChild(row, "왼쪽")
		if err != nil {
			return 0, err
		}
		down, err := d.node("core.settings-tab.order", "order:componentsheet.order:0:down")
		return value(row, number, label, down), err
	}
}

const (
	unreadGrid    = "a minimum of a grid column, which the drawn column exceeds by its share of the row"
	unreadOpacity = "the element tree holds no opacity, and the sheet page shows no disabled or missing state"
	unreadDemo    = "no part of a component: the wrapper width of a demonstration row, or the Gecko range thumb, which no host draws"
	unreadSource  = "the sheet page draws it only from a status value of the plugin surface, which the unit shell does not send"
	unreadState   = "a size or a part that the sheet page does not show"
	unreadBorder  = "the element tree holds no border width"
	unreadPainter = "the painter draws it inside an element, or the element folds the text that holds it"
)

// The measures that the element tree of the drawn sheet does not hold, with the reason: an opacity, a part that the painter draws
// without an element, a state that the sheet page does not show, and a part whose element folds its label into it. The captures of
// F1259-5-3 judge them.
var sheetUnread = map[string]string{
	"Button height.sm":               unreadState,
	"Button padding-x.sm":            unreadState,
	"Button font-size.sm":            unreadState,
	"Button icon-width":              unreadState,
	"Button icon-width.sm":           unreadState,
	"Text font-size":                 unreadState,
	"Chip padding-right.removable":   unreadState,
	"Chip badge-height":              unreadState,
	"Chip badge-font-size":           unreadState,
	"Chip remove-button":             unreadState,
	"Button padding-x":               unreadPainter,
	"Toggle knob-size":               unreadPainter,
	"Toggle knob-inset":              unreadPainter,
	"Toggle knob-travel":             unreadPainter,
	"Segmented option-padding-x":     unreadPainter,
	"Select padding-right":           unreadPainter,
	"Select gap":                     unreadPainter,
	"Text padding-x":                 unreadPainter,
	"Slider track-radius":            unreadPainter,
	"Slider track-min-width":         unreadPainter,
	"Slider thumb-size":              unreadPainter,
	"Slider thumb-border":            unreadPainter,
	"Slider value-box-padding-left":  unreadPainter,
	"Slider value-box-padding-right": unreadPainter,
	"Search icon-left":               unreadPainter,
	"Search padding-left":            unreadPainter,
	"Search padding-right":           unreadPainter,
	"Chip gap":                       unreadPainter,
	"Theme grid-min-column":          unreadGrid,
	"Theme card-padding":             unreadPainter,
	"Theme preview-height":           unreadPainter,
	"Theme preview-radius":           unreadPainter,
	"Order list-radius":              unreadPainter,
	"Order list-border-width":        unreadPainter,
	"Button border-width":            unreadBorder,
	"Segmented border-width":         unreadBorder,
	"Select border-width":            unreadBorder,
	"Text border-width":              unreadBorder,
	"Number border-width":            unreadBorder,
	"Chip border-width":              unreadBorder,
	"Button disabled-opacity":        unreadOpacity,
	"Toggle disabled-opacity":        unreadOpacity,
	"Segmented disabled-opacity":     unreadOpacity,
	"Select disabled-opacity":        unreadOpacity,
	"Text disabled-opacity":          unreadOpacity,
	"Number step-disabled-opacity":   unreadOpacity,
	"Number disabled-opacity":        unreadOpacity,
	"Slider disabled-opacity":        unreadOpacity,
	"Chip miss-opacity":              unreadOpacity,
	"Select design-width":            unreadDemo,
	"Select design-width.disabled":   unreadDemo,
	"Text design-width":              unreadDemo,
	"Text design-width.disabled":     unreadDemo,
	"Slider thumb-size.moz":          unreadDemo,
	"Slider design-width":            unreadDemo,
	"Search design-width":            unreadDemo,
	"Order design-width":             unreadDemo,
	"Badge height":                   unreadSource,
	"Badge padding-x":                unreadSource,
	"Badge gap":                      unreadSource,
	"Badge radius":                   unreadSource,
	"Badge font-size":                unreadSource,
	"Status column-1":                unreadSource,
	"Status gap":                     unreadSource,
	"Status padding-y":               unreadSource,
	"Status padding-x":               unreadSource,
	"Status list-radius":             unreadSource,
	"Status label-font-size":         unreadSource,
	"Status path-font-size":          unreadSource,
}

// contract: form-components-sheet.every-case
func TestEveryMeasureOfTheDesignSheetThatTheElementTreeHoldsIsTheValueThatMygoDraws(t *testing.T) {
	manifest, err := os.ReadFile("../../../docs/spec/cases/component-sheet/plugin.json")
	if err != nil {
		t.Fatal(err)
	}
	sheetText, err := os.ReadFile("../../../docs/spec/cases/form-components-sheet.json")
	if err != nil {
		t.Fatal(err)
	}
	var sheet struct {
		Components []struct {
			Name     string
			Measures []struct {
				Name   string
				Value  float32
				Source string
			}
		}
	}
	if err := json.Unmarshal(sheetText, &sheet); err != nil {
		t.Fatal(err)
	}
	stored := &storedHost{installed: `{"plugins":[{"id":"componentsheet","package":"@sok-check/component-sheet","version":"0.0.1",` +
		`"folder":"/installed/plugin","manifest":` + string(manifest) + `}]}`}
	f := startedShell(t, stored)
	f.tester.SetSize(1200, 800)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "componentsheet"})
	f.settle()
	muted := opaque(f.palette().Muted)
	drawn := sheetDrawn{t: t, tree: f.tester.ElementTree(), inked: func(name, item, text string) (ui.ElementNode, func(x, y float32) bool) {
		box, ok := exposedNode(f.tester.ElementTree(), name, item)
		if !ok {
			t.Fatalf("no element %s %s", name, item)
		}
		revealInPane(f, ui.Rect{X: box.Bounds.X, Y: box.Bounds.Y, W: box.Bounds.W, H: box.Bounds.H})
		box, _ = exposedNode(f.tester.ElementTree(), name, item)
		child, err := sheetChild(box, text)
		if err != nil {
			t.Fatal(err)
		}
		return child, func(x, y float32) bool { return closeTo(f.pixelOf(x, y), muted, 40) }
	}}
	var findings []string
	for _, component := range sheet.Components {
		for _, measure := range component.Measures {
			name := component.Name + " " + measure.Name
			reader, ok := sheetReaders[name]
			if !ok {
				continue
			}
			got, err := reader(drawn)
			if err != nil {
				findings = append(findings, name+": "+err.Error())
				continue
			}
			if math.Abs(float64(got-measure.Value)) > 0.5 {
				findings = append(findings, fmt.Sprintf("%s: %v, the design %v (%s)", name, got, measure.Value, measure.Source))
			}
		}
	}
	sort.Strings(findings)
	for _, finding := range findings {
		t.Error(finding)
	}
}

// Every measure of the design sheet is either read from the drawn sheet or named with the reason that the element tree does not hold it,
// so a measure added to the sheet fails until it is read or named.
func TestEveryMeasureOfTheDesignSheetIsReadFromTheMygoSheetOrNamedWithItsReason(t *testing.T) {
	sheetText, err := os.ReadFile("../../../docs/spec/cases/form-components-sheet.json")
	if err != nil {
		t.Fatal(err)
	}
	var sheet struct {
		Components []struct {
			Name     string
			Measures []struct{ Name string }
		}
	}
	if err := json.Unmarshal(sheetText, &sheet); err != nil {
		t.Fatal(err)
	}
	names := map[string]bool{}
	for _, component := range sheet.Components {
		for _, measure := range component.Measures {
			name := component.Name + " " + measure.Name
			names[name] = true
			_, read := sheetReaders[name]
			_, named := sheetUnread[name]
			if read == named {
				t.Errorf("%s: read %v and named %v; it must be exactly one", name, read, named)
			}
		}
	}
	for name := range sheetReaders {
		if !names[name] {
			t.Errorf("the reader %s is no measure of the sheet", name)
		}
	}
	for name := range sheetUnread {
		if !names[name] {
			t.Errorf("the named measure %s is no measure of the sheet", name)
		}
	}
}
