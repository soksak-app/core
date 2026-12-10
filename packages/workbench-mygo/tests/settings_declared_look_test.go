package workbench_test

import (
	"image/color"
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The settings tab draws its text in the UI font of the declaration, a proportional font, so a row label of narrow letters is narrower
// than one of wide letters (docs/spec/settings.md#pages).
func TestTheSettingsTabDrawsItsTextInTheUIFont(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"iiiiiiii","key":"narrow","default":false},`+
		`{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	narrow, wide := inkWidth(t, f, "iiiiiiii"), inkWidth(t, f, "WWWWWWWW")
	if wide < 2*narrow {
		t.Fatalf("the ink of the label of wide letters is %v wide and the one of narrow letters %v; a proportional font draws the wide one at least twice as wide", wide, narrow)
	}
}

// inkWidth is the width of the drawn letters of the text: from the first to the last column of its box that holds a pixel other than the
// background at the start of the box.
func inkWidth(t *testing.T, f *shellFixture, text string) float32 {
	t.Helper()
	box, ok := f.tester.Find(text)
	if !ok {
		t.Fatalf("the text %s is not drawn: %q", text, f.tester.Texts())
	}
	box = revealText(f, text)
	background := f.pixelOf(box.X, box.Y)
	first, last := float32(-1), float32(-1)
	for x := box.X; x < box.X+box.W; x += 0.5 {
		for y := box.Y; y < box.Y+box.H; y += 0.5 {
			if f.pixelOf(x, y) != background {
				if first < 0 {
					first = x
				}
				last = x
				break
			}
		}
	}
	if first < 0 {
		t.Fatalf("the text %s draws no pixel", text)
	}
	return last - first
}

// A row label is drawn in the text color, as the label of the design (docs/spec/settings.md#pages).
func TestARowLabelIsDrawnInTheTextColor(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg := themeToken(t, "midnight", "dark", "fg")
	label, ok := f.tester.Find("WWWWWWWW")
	if !ok {
		t.Fatalf("the label is not drawn: %q", f.tester.Texts())
	}
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 24 && int(y)-int(x) < 24 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	for y := label.Y; y < label.Y+label.H; y++ {
		for x := label.X; x < label.X+label.W; x++ {
			if near(f.pixelOf(x, y), fg) {
				return
			}
		}
	}
	t.Fatalf("no pixel of the label WWWWWWWW is the text color %v", fg)
}

// A declared section draws its rows in the box of the design: a row label starts the edge and set-row-pad-x after the start of the
// pane content, one rule line (.c-row of the design) stands between two rows, and the section label is in the text color (docs/spec/settings.md#pages).
func TestADeclaredSectionDrawsItsRowsInABox(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false},`+
		`{"component":"Toggle","label":"MMMMMMMM","key":"more","default":false}`)
	palette := f.palette()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-row-pad-x")
	paneX, _ := declared.Metric("set-pad-x")
	border := float64(palette.BorderWidth)
	pane := f.box("core.settings-tab.pane", "")
	first, _ := f.tester.Find("WWWWWWWW")
	if got := float64(first.X - pane.X); math.Abs(got-(paneX+border+padX)) > 0.5 {
		t.Fatalf("the row label starts %v after the pane; want the pane padding %v, the edge %v and set-row-pad-x %v", got, paneX, border, padX)
	}
	near := func(a, b color.RGBA, by int) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < by && int(y)-int(x) < by }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	edge := opaque(palette.Rule)
	top, bottom := f.box("core.settings-tab.set", "acme.wide"), f.box("core.settings-tab.set", "acme.more")
	line := false
	for y := top.Y + top.H; y < bottom.Y; y += 0.5 {
		if near(f.pixelOf(first.X, y), edge, 4) {
			line = true
		}
	}
	if !line {
		t.Fatalf("no rule line stands between the two rows of the section")
	}
	fg := opaque(palette.Fg)
	label, ok := f.tester.Find("S")
	if !ok {
		t.Fatalf("the section label S is not drawn: %q", f.tester.Texts())
	}
	for y := label.Y; y < label.Y+label.H; y += 0.5 {
		for x := label.X; x < label.X+label.W; x += 0.5 {
			if near(f.pixelOf(x, y), fg, 24) {
				return
			}
		}
	}
	t.Fatalf("no pixel of the section label S is the text color %v", fg)
}

// pageTextNodes are the text nodes of the page, right of the menu: the head, the pane and the foot of the tab. The name of the head is a
// heading and its description a paragraph (the spec roles), so they are text nodes too.
func pageTextNodes(f *shellFixture) []ui.ElementNode {
	start := f.box("core.settings-tab.pane", "").X
	var found []ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if (node.Role == ui.RoleText || node.Role == ui.RoleHeading || node.Role == ui.RoleParagraph) && node.Bounds.X >= start {
				found = append(found, node)
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found
}

// countText is the number of the nodes whose text is text.
func countText(nodes []ui.ElementNode, text string) int {
	n := 0
	for _, node := range nodes {
		if node.Text == text {
			n++
		}
	}
	return n
}

// declaredInstalledPluginPage opens the page of acme as an installed plugin: the operations state lists acme as installed, as the host
// does, so the page takes the installed state and not the card of an uninstalled plugin.
func declaredInstalledPluginPage(t *testing.T, items string) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+items+`,`, 1)
	stored.pluginHost().plugins = map[string]map[string]any{"acme": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	return f
}

// The page of an installed plugin draws its name and its description once, in the plugin head above the pane, and its rows enable and
// remove stand in the box of the design (docs/spec/settings.md#plugin-page).
func TestAPluginPageDrawsItsNameAndDescriptionOnceInTheHead(t *testing.T) {
	f := declaredInstalledPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	texts := pageTextNodes(f)
	if countText(texts, "Acme") != 1 || countText(texts, "the files") != 1 {
		t.Fatalf("the plugin page draws the name Acme %d times and the description %d times; want once each: %q", countText(texts, "Acme"), countText(texts, "the files"), f.tester.Texts())
	}
	pane := f.box("core.settings-tab.pane", "")
	// The name of the head is the text node of the page; a Find by label can return another element that carries the same label.
	var name ui.Rect
	for _, node := range texts {
		if node.Label == "Acme" {
			name = node.Bounds
		}
	}
	if name.Y+name.H > pane.Y {
		t.Fatalf("the name of the plugin stands at %v, inside the pane that starts at %v; want it in the head", name.Y, pane.Y)
	}
}

// The page of an uninstalled plugin draws its name twice: once as the page title above the pane, and once as the first row of the preview
// card, which the design draws as pluginPreviewC (docs/design/settings-projects-plugins.html, function pluginPreviewC, first row: the name of the plugin).
func TestAnUninstalledPluginPageDrawsItsNameInTheTitleAndInThePreviewRow(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	texts := pageTextNodes(f)
	if countText(texts, "Acme") != 2 || countText(texts, "the files") != 1 {
		t.Fatalf("the uninstalled page draws the name Acme %d times and the description %d times; want the name twice and the description once: %q", countText(texts, "Acme"), countText(texts, "the files"), f.tester.Texts())
	}
}

// The rows enable and remove of an installed plugin stand in the box of the design (docs/spec/settings.md#plugin-page).
func TestTheRowsOfAnInstalledPluginStandInTheBox(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:card")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-row-pad-x")
	paneX, _ := declared.Metric("set-pad-x")
	pane := f.box("core.settings-tab.pane", "")
	want := paneX + float64(f.palette().BorderWidth) + padX
	for _, label := range []string{"사용", "제거"} {
		row, ok := f.tester.Find(label)
		if !ok {
			t.Fatalf("no row %s: %q", label, f.tester.Texts())
		}
		if got := float64(row.X - pane.X); math.Abs(got-want) > 0.5 {
			t.Fatalf("the row %s starts %v after the pane; want it in the box at %v", label, got, want)
		}
	}
}

// The removal buttons of a plugin page are small buttons of the design: the remove button and its confirmation are danger buttons, and the cancel button is a ghost button
// (docs/spec/settings.md#plugin-page).
func TestTheRemovalButtonsOfAPluginPageAreDangerAndGhost(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:card")
	token := func(name string) color.RGBA { return themeToken(t, "midnight", "dark", name) }
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := declared.ChromeNumber("set-danger-edge-mix", "%")
	edge, no := token("edge"), token("no")
	mix := func(a, b uint8) uint8 { return uint8(float64(a)*share/100 + float64(b)*(1-share/100) + 0.5) }
	danger := color.RGBA{mix(no.R, edge.R), mix(no.G, edge.G), mix(no.B, edge.B), 255}
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 3 && int(y)-int(x) < 3 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	edgeOf := func(name string) color.RGBA {
		b := f.box(name, "")
		return f.pixelOf(b.X+b.W/2, b.Y+0.5)
	}
	if got := edgeOf("core.settings-tab.delete"); !near(got, danger) {
		t.Errorf("the button 제거… has the edge %v; want the danger edge %v", got, danger)
	}
	f.clickQuiet("core.settings-tab.delete", "")
	if got := edgeOf("core.settings-tab.confirm-yes"); !near(got, danger) {
		t.Errorf("the button 제거 has the edge %v; want the danger edge %v", got, danger)
	}
	if got := edgeOf("core.settings-tab.confirm-no"); !near(got, token("card")) {
		t.Errorf("the button 취소 has the edge %v; want no edge on the card %v", got, token("card"))
	}
}

// The value of a Slider is an editable number in a box of the input height and w-number-box wide, with the unit inside it; a number
// typed in the box runs the command of the slider (docs/spec/settings.md#controls).
func TestTheValueOfASliderIsAnEditableNumberBox(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Slider","label":"Gap","key":"gap","default":4,"min":0,"max":10,"step":1,"unit":"px"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	fieldH, _ := declared.Metric("field-h")
	width := float64(declared.Scale.Steps(13, 10)["w-number-box"])
	box := f.box("core.settings-tab.number-box", "acme.gap")
	if math.Abs(float64(box.H)-fieldH) > 0.5 || math.Abs(float64(box.W)-width) > 0.5 {
		t.Fatalf("the number box of acme.gap is %vx%v; want %vx%v", box.W, box.H, width, fieldH)
	}
	unit, ok := f.tester.Find("px")
	if !ok || unit.X < box.X || unit.X+unit.W > box.X+box.W {
		t.Fatalf("the unit px stands at %+v, outside the number box %+v", unit, box)
	}
	f.click("core.settings-tab.number-value", "acme.gap")
	f.tester.Key(ui.Cmd, ui.KeyA)
	f.tester.Type("7")
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if got := f.settingValues()["acme.gap"]; got != float64(7) {
		t.Fatalf("typing 7 in the number box stored acme.gap %v; want 7", got)
	}
}

// A text in the number box of a Slider that is not a number changes nothing, and the settings store refuses it through the error
// display path (docs/spec/settings.md#controls).
func TestANumberBoxRefusesATextThatIsNotANumber(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Slider","label":"Gap","key":"gap","default":4,"min":0,"max":10,"step":1,"unit":"px"}`)
	f.click("core.settings-tab.number-value", "acme.gap")
	f.tester.Key(ui.Cmd, ui.KeyA)
	f.tester.Type("abc")
	f.tester.Key(0, ui.KeyEnter)
	// The refusal is an error of the display path, which settle takes as a failure, so the test reads the errors itself.
	shown := f.shownErrors()
	if got := f.settingValues()["acme.gap"]; got != float64(4) {
		t.Fatalf("typing abc in the number box stored acme.gap %v; want 4", got)
	}
	if !slices.ContainsFunc(shown, func(text string) bool { return strings.Contains(text, "acme.gap") }) {
		t.Fatalf("typing abc in the number box showed no error of acme.gap: %q", shown)
	}
}

// A Button with iconOnly is the square icon button: it is as wide as it is high, the field height or the small button height, draws
// its icon and no visible label, and its label is its accessible name (docs/spec/settings.md#controls).
func TestAnIconOnlyButtonIsASquareWithoutAVisibleLabel(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Button","label":"더하기","icon":"settings-plus","iconOnly":true,"command":"core.settings.open"},`+
		`{"component":"Button","label":"빼기","icon":"settings-close","iconOnly":true,"size":"sm","command":"core.settings.open"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	fieldH, _ := declared.Metric("field-h")
	smallH, _ := declared.Metric("button-sm-h")
	buttons := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.button")
	if len(buttons) != 2 {
		t.Fatalf("the page of acme has %d buttons; want 2", len(buttons))
	}
	for i, want := range []struct {
		label string
		side  float64
	}{{"더하기", fieldH}, {"빼기", smallH}} {
		b := buttons[i]
		if math.Abs(float64(b.Bounds.W)-want.side) > 0.5 || math.Abs(float64(b.Bounds.H)-want.side) > 0.5 {
			t.Errorf("the icon button %s is %vx%v; want a square of %v", want.label, b.Bounds.W, b.Bounds.H, want.side)
		}
		if b.Label != want.label {
			t.Errorf("the icon button %s has the accessible name %q", want.label, b.Label)
		}
		if b.Text != "" {
			t.Errorf("the icon button %s draws the text %q; want no visible label", want.label, b.Text)
		}
	}
}

// A disabled Button takes no press and is drawn at the disabled opacity; a disabled Button may name no command, and its status then has
// no command (docs/spec/settings.md#controls).
func TestADisabledButtonTakesNoPress(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Button","label":"돌아가기","disabled":true,"command":"core.settings-tab.back"},`+
		`{"component":"Button","label":"준비 중","disabled":true}`)
	controls := f.controlsOf()
	var buttons []settingsControl
	for _, control := range controls {
		if control.Name == "core.settings-tab.button" {
			buttons = append(buttons, control)
		}
	}
	if len(buttons) != 2 || !buttons[0].Disabled || !buttons[1].Disabled || buttons[1].Command != nil {
		t.Fatalf("the buttons of the page are %+v; want two disabled buttons, the second without a command", buttons)
	}
	f.click("core.settings-tab.button", "")
	if _, ok := f.tester.Find("Acme"); !ok {
		t.Fatalf("the press of the disabled button 돌아가기 ran core.settings-tab.back: %q", f.tester.Texts())
	}
}

// A switch is the Toggle of the design (.set-toggle): set-toggle-w by set-toggle-h, an edge track with a knob in the text color while
// off, and a rail track with a knob in the text color on the accent while on (docs/spec/settings.md#controls).
func TestASwitchIsTheToggleOfTheDesign(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"꺼짐","key":"off","default":false},`+
		`{"component":"Toggle","label":"켜짐","key":"on","default":true}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	width, _ := declared.Metric("set-toggle-w")
	height, _ := declared.Metric("set-toggle-h")
	knob, _ := declared.Metric("set-knob")
	inset, _ := declared.Metric("set-knob-inset")
	palette := f.palette()
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 3 && int(y)-int(x) < 3 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	for _, want := range []struct {
		key         string
		track, knob color.RGBA
		knobX       float64
	}{
		{"acme.off", opaque(palette.Edge), opaque(palette.Fg), inset + knob/2},
		{"acme.on", opaque(palette.Rail), opaque(palette.AccFg), width - inset - knob/2},
	} {
		b := revealElement(f, "core.settings-tab.set", want.key)
		if math.Abs(float64(b.W)-width) > 0.5 || math.Abs(float64(b.H)-height) > 0.5 {
			t.Errorf("the switch %s is %vx%v; want %vx%v", want.key, b.W, b.H, width, height)
		}
		// The track between the knob and the far end, and the middle of the knob.
		trackX := float32(width - want.knobX)
		if got := f.pixelOf(b.X+trackX, b.Y+b.H/2); !near(got, want.track) {
			t.Errorf("the switch %s has the track %v; want %v", want.key, got, want.track)
		}
		if got := f.pixelOf(b.X+float32(want.knobX), b.Y+b.H/2); !near(got, want.knob) {
			t.Errorf("the switch %s has the knob %v; want %v", want.key, got, want.knob)
		}
	}
}
