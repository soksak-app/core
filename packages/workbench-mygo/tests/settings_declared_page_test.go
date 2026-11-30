package workbench_test

import (
	"encoding/json"
	"image/color"
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// declaredPluginPage opens the page of the plugin acme whose settings declare items as the items of its first section.
func declaredPluginPage(t *testing.T, items string) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+items+`,`, 1)
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	return f
}

// revealInPane scrolls the pane of the settings tab so that the box ends inside it, as a person scrolls to a row below the fold of the
// pane, and draws the next frame. A box that already ends inside the pane leaves the pane where it is. The records of the shell stay with
// the settle of the test, so a test that accepts a record reveals a row too.
func revealInPane(f *shellFixture, box ui.Rect) {
	f.t.Helper()
	pane := f.box("core.settings-tab.pane", "")
	if over := box.Y + box.H - pane.Y - pane.H; over > 0 {
		f.tester.Scroll(pane.X+pane.W/2, pane.Y+pane.H/2, 0, over)
		f.tester.Frame()
	}
}

// revealText scrolls the pane of the settings tab to the element of the text and returns the drawn box of the text. The element tree holds
// the whole box of the element, where the drawn box of a text below the fold is clipped to the pane.
func revealText(f *shellFixture, text string) ui.Rect {
	f.t.Helper()
	node, ok := nodeLabeled(f.tester.ElementTree(), text)
	if !ok {
		f.t.Fatalf("no element of the text %s: %q", text, f.tester.Texts())
	}
	revealInPane(f, node.Bounds)
	box, ok := f.tester.Find(text)
	if !ok {
		f.t.Fatalf("the text %s is not drawn: %q", text, f.tester.Texts())
	}
	return box
}

// revealElement scrolls the pane of the settings tab to the exposed element and returns its box.
func revealElement(f *shellFixture, name, item string) ui.Rect {
	f.t.Helper()
	revealInPane(f, f.box(name, item))
	return f.box(name, item)
}

// The list of a Select shows the label of each declared value and the hint of a value that declares one, as the web select lists them
// (docs/spec/settings.md#controls).
func TestTheListOfADeclaredSelectShowsTheLabelAndTheHintOfEachValue(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Select","label":"모델","key":"model","default":"m1","values":[{"value":"m1","label":"Model one","hint":"fast"},`+
		`{"value":"m2","label":"Model two"},{"value":"m3","label":"Model three","hint":"large"},{"value":"m4","label":"Model four"}]}`)
	f.click("core.settings-tab.choice", "acme.model")
	texts := f.tester.Texts()
	for _, want := range []string{"Model one", "fast", "Model two", "Model three", "large", "Model four"} {
		if !slices.Contains(texts, want) {
			t.Fatalf("the open select of acme.model shows no %q: %q", want, texts)
		}
	}
	if slices.Contains(texts, "m2") {
		t.Fatalf("the open select of acme.model shows the value m2 in place of its label: %q", texts)
	}
}

// exposedNodesOf returns every node of the element name in tree order.
func exposedNodesOf(nodes []ui.ElementNode, name string) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name {
			found = append(found, node)
		}
		found = append(found, exposedNodesOf(node.Children, name)...)
	}
	return found
}

// A Button that declares an icon draws the icon before its label, so it is wider than the Button of the same label without an icon by
// the icon size and the button gap of the declaration (docs/spec/settings.md#controls).
func TestADeclaredButtonDrawsItsIconBeforeItsLabel(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Button","label":"추가","icon":"settings-plus","command":"core.settings.open"},`+
		`{"component":"Button","label":"추가","command":"core.settings.open"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	icon, _ := declared.Metric("set-menu-icon")
	gap, _ := declared.Metric("set-btn-gap")
	buttons := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.button")
	if len(buttons) != 2 {
		t.Fatalf("the page of acme has %d buttons; want 2: %q", len(buttons), f.tester.Texts())
	}
	if got := float64(buttons[0].Bounds.W - buttons[1].Bounds.W); math.Abs(got-(icon+gap)) > 0.5 {
		t.Fatalf("the button with the icon is %v wider than the one without; want the icon %v and the gap %v", got, icon, gap)
	}
}

// A Button of each variant has the edge and the fill of the design: secondary the edge on the card, primary the rail, ghost none on the
// page, and danger the no color mixed into the edge on the card (docs/spec/settings.md#controls).
func TestEachButtonVariantHasTheEdgeAndTheFillOfTheDesign(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Button","label":"가","command":"core.settings.open"},`+
		`{"component":"Button","label":"나","variant":"primary","command":"core.settings.open"},`+
		`{"component":"Button","label":"다","variant":"ghost","command":"core.settings.open"},`+
		`{"component":"Button","label":"라","variant":"danger","command":"core.settings.open"}`)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	token := func(name string) color.RGBA { return themeToken(t, "midnight", "dark", name) }
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := declared.ChromeNumber("set-danger-edge-mix", "%")
	edge, no := token("edge"), token("no")
	mix := func(a, b uint8) uint8 { return uint8(float64(a)*share/100 + float64(b)*(1-share/100) + 0.5) }
	danger := color.RGBA{mix(no.R, edge.R), mix(no.G, edge.G), mix(no.B, edge.B), 255}
	want := []struct {
		name       string
		edge, fill color.RGBA
	}{
		{"secondary", edge, token("card")}, {"primary", token("rail"), token("rail")}, {"ghost", token("card"), token("card")}, {"danger", danger, token("card")},
	}
	buttons := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.button")
	if len(buttons) != len(want) {
		t.Fatalf("the page of acme has %d buttons; want %d", len(buttons), len(want))
	}
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 3 && int(y)-int(x) < 3 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	for i, w := range want {
		b := buttons[i].Bounds
		// The middle of the 1-point top edge, a whole pixel of the edge wherever the button starts within a pixel.
		if got := f.pixelOf(b.X+b.W/2, b.Y+0.5); !near(got, w.edge) {
			t.Errorf("the %s button has the edge %v; want %v", w.name, got, w.edge)
		}
		if got := f.pixelOf(b.X+2, b.Y+b.H/2); !near(got, w.fill) {
			t.Errorf("the %s button has the fill %v; want %v", w.name, got, w.fill)
		}
	}
}

// A Theme item draws one swatch per theme of the catalog, whose press stores the theme of the application (docs/spec/settings.md#controls).
func TestADeclaredThemeDrawsTheSwatchesOfTheCatalog(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Theme","label":"테마","key":"theme","default":"midnight"}`)
	revealElement(f, "core.settings-tab.theme", "theme:paper")
	f.click("core.settings-tab.theme", "theme:paper")
	f.settle()
	if got := f.settingValues()["theme"]; got != "paper" {
		t.Fatalf("the swatch paper of the plugin page leaves the theme at %v", got)
	}
}

// A Chip item draws one chip per value with its label, and a removable chip has the × that runs the item command with the value of
// the chip (docs/spec/settings.md#controls).
func TestADeclaredChipDrawsEachValueAndItsRemove(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Chip","label":"칩","values":[{"value":"dom","label":"DOM"},{"value":"css","label":"CSS"}],`+
		`"command":"core.settings.open","remove":true}`)
	for _, value := range []string{"dom", "css"} {
		if !f.has("core.settings-tab.value-chip", value) {
			t.Fatalf("no chip of %s: %q", value, f.tester.Texts())
		}
		control, ok := findControl(f.controlsOf(), "core.settings-tab.row-act", value)
		if !ok || control.Command == nil || control.Command.Name != "core.settings.open" || control.Command.Params["value"] != value {
			t.Fatalf("the × of the chip %s is %+v; want core.settings.open with the value %s", value, control, value)
		}
	}
	if !slices.Contains(f.tester.Texts(), "DOM") {
		t.Fatalf("the chip dom does not show its label DOM: %q", f.tester.Texts())
	}
}

// A Search item is one line that runs its command with each typed text as query and keeps the text (docs/spec/settings.md#controls).
// A Search of a plugin page is the element core.settings-tab.item-search keyed by its command, not the menu field core.settings-tab.find.
func TestADeclaredSearchRunsItsCommandWithTheTypedText(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Search","label":"찾기","placeholder":"설치된 플러그인 찾기","command":"core.settings-tab.search"}`)
	f.click("core.settings-tab.item-search", "core.settings-tab.search")
	f.tester.Type("abc")
	f.settle()
	control, ok := findControl(f.controlsOf(), "core.settings-tab.item-search", "core.settings-tab.search")
	if !ok || control.Command == nil || control.Command.Name != "core.settings-tab.search" {
		t.Fatalf("the search of the plugin page is %+v; want core.settings-tab.item-search keyed by core.settings-tab.search", control)
	}
	if got := f.modal().Query; got != "abc" {
		t.Fatalf("the typed text ran core.settings-tab.search with %q; want abc", got)
	}
	if control.Value == nil || *control.Value != "abc" {
		t.Fatalf("the search of the plugin page holds %v after the rebuild of the tab; want the typed text abc", control.Value)
	}
}

// An Order item of a plugin stores an order of the four sides, each once, and a value of another form is refused with the reason of the
// web workbench (docs/spec/settings.md#controls).
func TestADeclaredOrderStoresAnOrderOfTheFourSides(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Order","label":"순서","key":"sides","default":["left","right","top","bottom"]}`)
	for _, value := range []any{[]any{"left", "left", "top", "bottom"}, "left"} {
		_, err := f.shell.Registry().Run("core.settings.change", json.RawMessage(mustJSON(t, map[string]any{"key": "acme.sides", "value": value, "scope": "common"})))
		if err == nil || !strings.Contains(err.Error(), "Invalid setting acme.sides: order value must hold the four sides, each once") {
			t.Fatalf("the order %v of acme.sides: %v", value, err)
		}
	}
	revealElement(f, "core.settings-tab.order", "order:acme.sides:0:down")
	f.click("core.settings-tab.order", "order:acme.sides:0:down")
	f.settle()
	if got := f.settingValues()["acme.sides"]; !slices.Equal(got.([]any), []any{"right", "left", "top", "bottom"}) {
		t.Fatalf("the ↓ of the first side of acme.sides stored %v", got)
	}
}

// declaredPageErrors opens the plugin page of acme with the items added to its first section and returns the errors that the error
// display path shows, without failing on them.
func declaredPageErrors(t *testing.T, items string) []string {
	t.Helper()
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[`+items+`,`, 1)
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	return f.shownErrors()
}

// A Search runs its command for each change, so a Search without a command is refused, and the error names the component and the
// command (docs/spec/settings.md#controls).
func TestADeclaredSearchWithoutACommandIsRefused(t *testing.T) {
	shown := declaredPageErrors(t, `{"component":"Search","label":"Find","placeholder":"찾기"}`)
	if !slices.ContainsFunc(shown, func(text string) bool { return strings.Contains(text, "Search") && strings.Contains(text, "command") }) {
		t.Fatalf("a Search without a command shows the errors %q; want one that names Search and command", shown)
	}
}

// A placeholder or a shortcut on a component that takes neither is refused by name, so no value of a declaration is dropped
// (docs/spec/settings.md#controls).
func TestADeclaredSearchFieldOnAnotherComponentIsRefused(t *testing.T) {
	for field, item := range map[string]string{
		"shortcut":    `{"component":"Toggle","label":"Dim","key":"dim","default":false,"shortcut":"core.settings-tab.find.focus"}`,
		"placeholder": `{"component":"Toggle","label":"Dim","key":"dim","default":false,"placeholder":"x"}`,
	} {
		shown := declaredPageErrors(t, item)
		if !slices.ContainsFunc(shown, func(text string) bool { return strings.Contains(text, "unknown field "+field) }) {
			t.Errorf("the item %s shows the errors %q; want one that names the field %s", item, shown, field)
		}
	}
}

// A choice whose value equals its warnIf draws its warn text under the control, and another value draws no warn text
// (docs/spec/settings.md#declarations).
func TestTheDeclaredChoiceDrawsItsWarningLineWhenItsValueIsWarnIf(t *testing.T) {
	const warn = "모든 member가 확인 없이 명령을 실행한다."
	item := func(warnIf string) string {
		return `{"component":"Segmented","label":"모드","key":"warnmode","default":"a","values":[{"value":"a","label":"A"},{"value":"b","label":"B"}],` +
			`"warnIf":"` + warnIf + `","warn":"` + warn + `"}`
	}
	if !slices.Contains(declaredPluginPage(t, item("a")).tester.Texts(), warn) {
		t.Fatalf("the value a equals warnIf a, and the warning line %q is not drawn", warn)
	}
	if slices.Contains(declaredPluginPage(t, item("b")).tester.Texts(), warn) {
		t.Fatalf("the value a differs from warnIf b, and the warning line %q is drawn", warn)
	}
}
