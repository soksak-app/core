package workbench_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"image"
	"image/color"
	"math"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// modalStatus is the value of core.settings-tab.
type modalStatus struct {
	Open    bool     `json:"-"`
	Page    string   `json:"page"`
	Scope   string   `json:"scope"`
	Query   string   `json:"query"`
	Listed  []string `json:"listed"`
	Plugin  *string  `json:"plugin"`
	Editing *string  `json:"editing"`
	Scroll  float64  `json:"scroll"`
	Errors  []struct {
		Key  string `json:"key"`
		Text string `json:"text"`
	} `json:"errors"`
	Missing []string `json:"missing"`
	Results *struct {
		Settings []string `json:"settings"`
		Plugins  []string `json:"plugins"`
		Catalog  int      `json:"catalog"`
	} `json:"results"`
	Rows []struct {
		Key         string  `json:"key"`
		Name        string  `json:"name"`
		Description *string `json:"description"`
	} `json:"rows"`
	Card struct {
		X, Y, W, H float64
	} `json:"card"`
	Pane struct {
		X, Y, W, H float64
	} `json:"pane"`
	Controls []struct {
		Name     string   `json:"name"`
		Index    int      `json:"index"`
		Key      *string  `json:"key"`
		Label    string   `json:"label"`
		Badge    string   `json:"badge,omitempty"`
		Title    string   `json:"title,omitempty"`
		On       *bool    `json:"on"`
		Value    *string  `json:"value"`
		Options  []string `json:"options"`
		Disabled bool     `json:"disabled"`
		Primary  bool     `json:"primary"`
		Icon     string   `json:"icon"`
		Groups   []struct {
			Label  string   `json:"label"`
			Values []string `json:"values"`
		} `json:"groups"`
		Command *struct {
			Name   string         `json:"name"`
			Params map[string]any `json:"params"`
		} `json:"command"`
	} `json:"controls"`
}

func (f *shellFixture) modal() modalStatus {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.settings-tab")
	if err != nil {
		f.t.Fatal(err)
	}
	text, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	var status modalStatus
	if err := json.Unmarshal(text, &status); err != nil {
		f.t.Fatal(err)
	}
	status.Open = value != nil
	return status
}

func (s modalStatus) keys(name string) []string {
	var keys []string
	for _, control := range s.Controls {
		if control.Name == name && control.Key != nil {
			keys = append(keys, *control.Key)
		}
	}
	return keys
}

// labelsWithKeyPrefix is the labels of the controls of one name whose keys start with prefix, so the chips of one set are counted
// on their own: a set that is edited draws its chips in its row and in its editor (docs/spec/settings.md#pages).
func (s modalStatus) labelsWithKeyPrefix(name, prefix string) []string {
	var labels []string
	for _, control := range s.Controls {
		if control.Name == name && control.Key != nil && strings.HasPrefix(*control.Key, prefix) {
			labels = append(labels, control.Label)
		}
	}
	return labels
}

func (s modalStatus) labels(name string) []string {
	var labels []string
	for _, control := range s.Controls {
		if control.Name == name {
			labels = append(labels, control.Label)
		}
	}
	return labels
}

// acmeDocument is the document of two installed plugins: one with a surface, sections and settings, and one without them.
const acmeDocument = `{"plugins":[
	{"id":"plain","package":"plain","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"plain","name":"Plain","description":"nothing","contributes":{}}},
	{"id":"acme","package":"acme","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"acme","name":"Acme","description":"the files",
		"mark":"Ac","icon":"<path d=\"M1 1h14\"/>","exposes":{"commands":[{"name":"acme.copy","description":"copies","params":{"type":"object","properties":{}},"result":{"type":"null"}}]},
		"surface":{"composition":{"kind":"view","page":"a.html"},"menu":[{"command":"acme.copy","title":"복사"}],
			"params":{"type":"object","properties":{"path":{"type":"string"}}}},
		"sections":[{"id":"acme.files","name":"파일","composition":{"kind":"view","page":"f.html"},"height":"fill"},
			{"id":"acme.git","name":"변경","composition":{"kind":"view","page":"g.html"},"height":120}],
		"settings":[{"id":"main","label":"Main","description":"Sample page.","sections":[{"id":"s","label":"S","items":[{"component":"Number","label":"수준","description":"높을수록 많다","key":"level","min":1,"max":5,"default":2},
			{"component":"Segmented","label":"방식","key":"mode","values":[{"value":"a","label":"a"},{"value":"b","label":"b"}],"default":"a"}]}]}]}}]}`

func acme() *storedHost {
	return &storedHost{
		common:    map[string]any{"sets": []any{map[string]any{"id": "set-1", "title": "하나", "sections": []any{"acme.files"}, "layout": "list"}}, "links": []any{}},
		installed: acmeDocument,
	}
}

func opened(t *testing.T) *shellFixture {
	t.Helper()
	f := newShell(t, acme())
	f.click("core.chrome.settings", "")
	return f
}

// A refused change of the settings is an invalid argument of the command, as the page answers it (docs/spec/settings.md).
func TestARefusedSettingsChangeIsInvalidParams(t *testing.T) {
	f := openedShell(t)
	for name, params := range map[string]map[string]any{
		"core.settings.set":         {"patch": map[string]any{"projectOpening": "tabs"}, "scope": "project"},
		"core.settings.change":      {"key": "unknown", "value": 1, "scope": "common"},
		"core.settings.link":        {"place": "left", "set": "no-such-set"},
		"core.settings.sets.update": {"id": "no-such-set", "title": "x"},
		"core.settings.sets.row":    {"id": "no-such-set", "action": "add"},
	} {
		var refused *workbench.Refusal
		if err := f.finish(name, params); !errors.As(err, &refused) || refused.Code != workbench.InvalidParams {
			t.Errorf("%s answered %#v, want %d", name, err, workbench.InvalidParams)
		}
	}
}

func TestTheSearchOfThePluginsPersistsWhileTheTabIsReopened(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.search", map[string]any{"query": "acm"})
	f.run("core.settings.close", nil)
	f.click("core.chrome.settings", "")
	if status := f.modal(); status.Page != "installed" || status.Query != "acm" || !slices.Equal(status.Listed, []string{"acme"}) {
		t.Fatalf("after opening again %+v", status)
	}
}

func TestTheProjectScopeExistsOnlyWhileAProjectIsSelected(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	if got := f.modal().keys("core.settings-tab.scope"); len(got) != 0 {
		t.Fatalf("the project home shows scopes %q", got)
	}
}

func TestASwitchAndASwatchRunTheirCommandAndTheChangeIsWritten(t *testing.T) {
	f := opened(t)
	f.click("core.settings-tab.theme", "theme:paper")
	values := f.settingValues()
	if values["theme"] != "paper" {
		t.Fatalf("theme %v", values["theme"])
	}
	f.tester.SetSize(1200, 2400)
	f.settle()
	f.click("core.settings-tab.set", "dim")
	if f.settingValues()["dim"] != true {
		t.Fatalf("dim %v", f.settingValues()["dim"])
	}
	if len(f.host.settings) != 2 || f.host.settings[1]["patch"].(map[string]any)["dim"] != true {
		t.Fatalf("writes %+v", f.host.settings)
	}
}

func TestASelectBoxASliderAndADebugSwitchChangeTheirSettings(t *testing.T) {
	f := opened(t)
	// The window is tall enough to show the whole general section, whose sidebar group holds the four sides and their order.
	f.tester.SetSize(1200, 3200)
	f.settle()
	// The mode is a Select of the design (docs/design/settings-projects-plugins.html, type select), so it opens its options and a press takes one of them.
	f.click("core.settings-tab.choice", "mode")
	if err := f.tester.Click("밝음"); err != nil {
		t.Fatalf("%v; the texts are %q", err, f.tester.Texts())
	}
	f.settle()
	if f.settingValues()["mode"] != "light" {
		t.Fatalf("mode %v", f.settingValues()["mode"])
	}
	f.click("core.settings-tab.choice", "font")
	if err := f.tester.Click("JetBrains Mono"); err != nil {
		t.Fatalf("%v; the texts are %q", err, f.tester.Texts())
	}
	f.settle()
	if f.settingValues()["font"] != "mono-jet" {
		t.Fatalf("font %v", f.settingValues()["font"])
	}
	slider, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "gap")
	if !ok {
		t.Fatal("no slider of the gap")
	}
	f.tester.ClickAt(slider.Bounds.X+slider.Bounds.W/2, slider.Bounds.Y+slider.Bounds.H/2)
	f.settle()
	if got := f.settingValues()["gap"].(float64); got == 12 || got != float64(int(got)) {
		t.Fatalf("gap %v", got)
	}
	f.run("core.settings-tab.nav", map[string]any{"page": "diag"})
	f.settle()
	f.click("core.settings-tab.debug", "")
	if value := f.settingValues()["diagnostics.performance"]; value != true {
		t.Fatalf("the debug switch %v", value)
	}
}

func TestTheKeysOfAnOpenSelectBoxChooseItsItem(t *testing.T) {
	f := opened(t)
	f.click("core.settings-tab.choice", "font")
	f.tester.Key(0, ui.KeyDown)
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if f.settingValues()["font"] != "mono-jet" {
		t.Fatalf("font %v", f.settingValues()["font"])
	}
	if !f.modal().Open {
		t.Fatal("the keys closed the settings tab")
	}
}

// Each segment of the layout of the edited set is a control of the status with the command of its layout, as each segment of the page is
// an element (docs/spec/settings.md#status); a check runs the segment of the layout that it wants.
func TestEachLayoutSegmentOfTheSetEditorIsAControlOfTheStatus(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.run("core.settings-tab.edit", map[string]any{"set": "set-1"})
	var layouts []string
	for _, control := range f.modal().Controls {
		if control.Name != "core.settings-tab.layout" {
			continue
		}
		if control.Command == nil || control.Command.Name != "core.settings.sets.update" || control.Command.Params["id"] != "set-1" {
			t.Fatalf("the layout control %+v does not run core.settings.sets.update of set-1", control)
		}
		layout, _ := control.Command.Params["layout"].(string)
		layouts = append(layouts, layout)
	}
	if strings.Join(layouts, ",") != "list,tabs" {
		t.Fatalf("the layout controls of the status set the layouts %q, want list and tabs", layouts)
	}
}

// The key of an order button in the status is the key of its order, as the page reports it (docs/spec/settings.md#status); the buttons
// are told apart by the order that each one sets.
func TestTheOrderButtonsReportTheKeyOfTheirOrder(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	buttons := 0
	for _, control := range f.modal().Controls {
		if control.Name != "core.settings-tab.order" {
			continue
		}
		buttons++
		if control.Key == nil || *control.Key != "sidebarOrder" {
			t.Fatalf("the order button %q reports the key %v, want sidebarOrder", control.Label, control.Key)
		}
	}
	if buttons != 8 {
		t.Fatalf("the workspace page has %d order buttons, want 8", buttons)
	}
}

func TestATitleIsSavedWhenTheFieldSubmits(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.run("core.settings-tab.edit", map[string]any{"set": "set-1"})
	// The saved title is the label of the card of set-1, which changes only when the field submits.
	savedTitle := func() string {
		for _, control := range f.modal().Controls {
			if control.Name == "core.settings-tab.set-card" && control.Key != nil && *control.Key == "set-1" {
				return control.Label
			}
		}
		return ""
	}
	f.click("core.settings-tab.set-title", "title:set-1")
	f.tester.Key(ui.Cmd, ui.KeyA)
	f.tester.Type("둘")
	f.settle()
	if savedTitle() == "둘" {
		t.Fatal("a key saved the title")
	}
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if got := savedTitle(); got != "둘" {
		t.Fatalf("the saved title is %q", got)
	}
}

func TestThePositionOfThePaneHoldsUntilAnotherPageShows(t *testing.T) {
	f := opened(t)
	f.tester.SetSize(1200, 360)
	f.settle()
	pane, _ := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	// The pointer stays inside the pane, which spans y 84 to 360 of the 360 pt window; a point below the window reaches no element.
	f.tester.Scroll(pane.Bounds.X+300, pane.Bounds.Y+pane.Bounds.H/2, 0, 200)
	f.settle()
	moved := 0.0
	read := func() float64 {
		value, err := f.shell.Registry().Read("core.settings-tab")
		if err != nil {
			t.Fatal(err)
		}
		text, _ := json.Marshal(value)
		var status struct{ Scroll float64 }
		if err := json.Unmarshal(text, &status); err != nil {
			t.Fatal(err)
		}
		return status.Scroll
	}
	if moved = read(); moved <= 0 {
		t.Fatalf("scroll %v", moved)
	}
	f.run("core.settings.change", map[string]any{"key": "dim", "value": "true"})
	if got := read(); got != moved {
		t.Fatalf("a change moved the content from %v to %v", moved, got)
	}
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	if got := read(); got != 0 {
		t.Fatalf("another section starts at %v", got)
	}
}

// The first group of a plugin page, the card of the plugin, has no name. With no group to reveal, no group of the page is revealed, so
// the pane keeps the position that the wheel gives it (docs/spec/settings.md#menu).
func TestAPluginPageKeepsThePositionOfTheWheel(t *testing.T) {
	f := startedShell(t, acme())
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no pane of the settings tab")
	}
	f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, 200)
	f.settle()
	value, err := f.shell.Registry().Read("core.settings-tab")
	if err != nil {
		t.Fatal(err)
	}
	text, _ := json.Marshal(value)
	var status struct{ Scroll float64 }
	if err := json.Unmarshal(text, &status); err != nil {
		t.Fatal(err)
	}
	if status.Scroll != 200 {
		t.Fatalf("the wheel scrolled the plugin page by 200 and the pane stands at %v", status.Scroll)
	}
}

func TestTheProjectScopeShowsTheFolderAndResetsAnOverride(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings.change", map[string]any{"key": "gap", "value": 2.0, "scope": "project"})
	status := f.modal()
	if got := status.keys("core.settings-tab.reset"); !slices.Equal(got, []string{"reset:gap"}) {
		t.Fatalf("resets %q", got)
	}
	if slices.Contains(status.keys("core.settings-tab.set"), "projectOpening") {
		t.Fatal("the project scope has a global setting")
	}
	last := f.host.settings[len(f.host.settings)-1]
	if last["id"] == "" || last["patch"].(map[string]any)["gap"] != 2.0 {
		t.Fatalf("write %+v", last)
	}
	f.tester.SetSize(1200, 2400)
	f.settle()
	f.click("core.settings-tab.reset", "reset:gap")
	if len(f.modal().keys("core.settings-tab.reset")) != 0 {
		t.Fatal("the reset leaves the override")
	}
}

// The ↑ and ↓ buttons of the sidebar list are titled Up and Down, and the title shows as a tip while the pointer rests on the button
// (docs/spec/settings.md#pages).
func TestTheSidebarOrderButtonsShowTheirTitlesAsTips(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	tipCount := func(text string) int {
		count := 0
		for _, got := range f.tester.Texts() {
			if got == text {
				count++
			}
		}
		return count
	}
	for _, button := range []struct{ key, title string }{{"order:sidebarOrder:1:up", "위로"}, {"order:sidebarOrder:0:down", "아래로"}} {
		node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.order", button.key)
		if !ok {
			t.Fatalf("no order button %s", button.key)
		}
		before := tipCount(button.title)
		f.tester.Move(node.Bounds.X+node.Bounds.W/2, node.Bounds.Y+node.Bounds.H/2)
		f.tester.Advance(700 * time.Millisecond)
		if got := tipCount(button.title); got != before+1 {
			t.Errorf("the tip %s of %s does not show: %d, then %d", button.title, button.key, before, got)
		}
	}
}

// The project scope marks for reset each overridden side switch, the side links and sidebarOrder, and a reset removes only its key
// (docs/spec/settings.md#pages).
func TestTheProjectScopeResetsEachOverriddenSideSetting(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings.change", map[string]any{"key": "top", "value": false, "scope": "project"})
	f.run("core.settings.change", map[string]any{"key": "sidebarOrder", "value": []string{"top", "left", "right", "bottom"}, "scope": "project"})
	// The project sets hold every set of the common list, so the common links stay valid when the project links are reset: a project
	// list of sets replaces the common list, and a link must name a set that its scope holds (docs/spec/settings.md#stored-sets-and-links).
	common := f.settingValues()["sets"].([]any)
	commonSetID := common[0].(map[string]any)["id"].(string)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sets": common, "links": []any{map[string]any{"place": "left", "plugin": nil, "set": commonSetID}}}, "scope": "project"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	// The workspace list resets its overridden side switches, side links and sidebarOrder in one button with all three kinds of key
	// (docs/spec/settings.md#scope-of-a-control); the overridden switch top keeps its own reset mark too.
	if got := f.modal().keys("core.settings-tab.reset"); !slices.Equal(got, []string{"reset:top", "reset:top,links,sidebarOrder"}) {
		t.Fatalf("the reset marks are %q", got)
	}
	// Every reset mark stands inside the window, which is 1200 pt wide, so each one takes a press.
	for _, key := range []string{"reset:top", "reset:top,links,sidebarOrder"} {
		if node, _ := exposedNode(f.tester.ElementTree(), "core.settings-tab.reset", key); node.Bounds.X+node.Bounds.W > 1200 {
			t.Fatalf("the reset mark %s stands at %+v, past the window", key, node.Bounds)
		}
	}
	f.click("core.settings-tab.reset", "reset:top,links,sidebarOrder")
	// The reset covers the overridden switch top too, so no override and no reset mark remains.
	if got := f.modal().keys("core.settings-tab.reset"); len(got) != 0 {
		t.Fatalf("after the reset of top, links and sidebarOrder the marks are %q", got)
	}
}

func (f *shellFixture) settingValues() map[string]any {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.settings")
	if err != nil {
		f.t.Fatal(err)
	}
	return value.(workbench.SettingsStatus).Values
}

func TestAModeOfTheThemeRepaintsTheWorkbench(t *testing.T) {
	f := opened(t)
	dark := f.tester.Image().RGBAAt(2, 2)
	f.run("core.settings.theme", map[string]any{"name": "paper", "mode": "light"})
	f.run("core.settings.close", map[string]any{})
	if light := f.tester.Image().RGBAAt(2, 2); light == dark {
		t.Fatalf("the background stays %v", dark)
	}
}

// A view without a background of its own shows the window through the hole of its element, so the window takes the color of the cards.
func TestTheWindowBehindTheSurfacesTakesTheCardColorOfTheTheme(t *testing.T) {
	f := opened(t)
	if got := f.host.backdrops; len(got) == 0 || got[len(got)-1] != "#171923" {
		t.Fatalf("the backdrops are %q", got)
	}
	f.run("core.settings.theme", map[string]any{"name": "paper", "mode": "light"})
	f.run("core.settings.close", map[string]any{})
	if got := f.host.backdrops; got[len(got)-1] != "#f7f7f7" {
		t.Fatalf("the backdrops are %q", got)
	}
}

func TestThePluginListFiltersByNameIdAndDescription(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	if status := f.modal(); !slices.Equal(status.Listed, []string{"acme", "plain"}) {
		t.Fatalf("listed %q", status.Listed)
	}
	f.run("core.settings-tab.search", map[string]any{"query": "NOTHING"})
	if status := f.modal(); !slices.Equal(status.Listed, []string{"plain"}) {
		t.Fatalf("listed %q", status.Listed)
	}
	f.run("core.settings-tab.search", map[string]any{"query": "zzz"})
	if !f.tester.HasText("맞는 플러그인이 없다.") {
		t.Fatalf("texts %q", f.tester.Texts())
	}
}

func TestAPluginPageShowsItsSettingsSectionsAndSidebarChoices(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:acme")
	status := f.modal()
	if status.Plugin == nil || *status.Plugin != "acme" || len(status.Rows) != 2 || status.Rows[0].Name != "수준" || *status.Rows[0].Description != "높을수록 많다" {
		t.Fatalf("status %+v", status)
	}
	// A setting control keeps the element name of its form, so the keys are read from every control.
	var keys []string
	for _, control := range status.Controls {
		if control.Key != nil {
			keys = append(keys, *control.Key)
		}
	}
	for _, want := range []string{"acme.level", "acme.mode", "link:window-left:acme", "link:window-right:acme", "link:window-top:acme", "link:window-bottom:acme", "link:card-left:acme", "link:card-bottom:acme"} {
		if !slices.Contains(keys, want) {
			t.Fatalf("no control %s in %q", want, keys)
		}
	}
	if !f.tester.HasText("파일") || !f.tester.HasText("변경") {
		t.Fatalf("texts %q", f.tester.Texts())
	}
	f.click("core.settings-tab.back", "")
	if f.modal().Plugin != nil {
		t.Fatal("목록 leaves the page")
	}
	_, err := f.shell.Registry().Run("core.settings-tab.plugin", json.RawMessage(`{"plugin":"gone"}`))
	if err == nil || err.Error() != "plugin gone is not listed" {
		t.Fatalf("a plugin that the state does not list: %v", err)
	}
}

func TestAPluginWithoutASurfaceHasNoCardChoices(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:plain")
	keys := f.modal().keys("core.settings-tab.set")
	if slices.ContainsFunc(keys, func(key string) bool { return strings.HasPrefix(key, "link:card-") }) {
		t.Fatalf("keys %q", keys)
	}
}

func TestTheSidebarsSectionCreatesEditsAndDeletesSets(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	if f.tester.HasText("· 쓰는 곳:") {
		t.Fatalf("a set without a link shows the usage line; the texts are %q", f.tester.Texts())
	}
	f.click("core.settings-tab.create", "")
	status := f.modal()
	if status.Editing == nil || *status.Editing != "set-2" {
		t.Fatalf("the new set is not edited: %+v", status)
	}
	// The add action appends the section that the select Add section… names (docs/spec/settings.md#pages).
	// The edited set draws its chips in its row and in its editor, and only the chips of the editor have the ×, so each count is 1 per chip.
	before := len(status.labelsWithKeyPrefix("core.settings-tab.row-act", "remove:set-2:"))
	f.run("core.settings.sets.row", map[string]any{"id": "set-2", "action": "add", "section": "acme.files"})
	f.run("core.settings.sets.row", map[string]any{"id": "set-2", "action": "add", "section": "acme.git"})
	status = f.modal()
	if got := status.labelsWithKeyPrefix("core.settings-tab.row-act", "remove:set-2:"); len(got) != before+2 {
		t.Fatalf("after two adds the chips of the set show the removal acts %q, before %d", got, before)
	}
	f.run("core.settings.sets.row", map[string]any{"id": "set-2", "action": "remove", "index": 0})
	if got := f.modal().labelsWithKeyPrefix("core.settings-tab.row-act", "remove:set-2:"); len(got) != before+1 {
		t.Fatalf("after a removal the chips of the set show %q, before %d", got, before)
	}
	f.click("core.settings-tab.edit", "done:set-2")
	if f.modal().Editing != nil {
		t.Fatal("완료 leaves the editor")
	}
	f.click("core.settings-tab.delete", "delete:set-2")
	f.run("core.settings-tab.confirm", map[string]any{"kind": "set", "id": "set-2", "answer": "yes"})
	f.settle()
	if got := f.modal().labels("core.settings-tab.set-card"); len(got) != 1 {
		t.Fatalf("the sets after the deletion are %q", got)
	}
}

// The select Add section… adds the section it names, and a section that the set already holds is refused (docs/spec/settings.md#pages).
func TestTheSectionAddAddsTheNamedSectionAndRefusesARepeat(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	f.run("core.settings.sets.row", map[string]any{"id": "set-2", "action": "add", "section": "acme.git"})
	// The chip of the row and the chip of the editor (docs/spec/settings.md#pages).
	if got := f.modal().labelsWithKeyPrefix("core.settings-tab.value-chip", "chip:set-2:"); !slices.Equal(got, []string{"변경", "변경"}) {
		t.Fatalf("the chips of the set after adding 변경 are %q", got)
	}
	var refused *workbench.Refusal
	if err := f.finish("core.settings.sets.row", map[string]any{"id": "set-2", "action": "add", "section": "acme.git"}); !errors.As(err, &refused) || refused.Code != workbench.InvalidParams {
		t.Fatalf("a repeated section answered %#v, want %d", err, workbench.InvalidParams)
	}
}

func TestTheEnvironmentValueReplacesTheDefaultOfThePlugin(t *testing.T) {
	// The environment of this test names the declared key of the plugin, which replaces the default of its item.
	var document map[string]any
	if err := json.Unmarshal(environment(t), &document); err != nil {
		t.Fatal(err)
	}
	document["settings"] = map[string]any{"textprobe": map[string]any{"cursor.shape": "block"}}
	withSetting, err := json.Marshal(document)
	if err != nil {
		t.Fatal(err)
	}
	f := newShell(t, &storedHost{environment: withSetting, installed: `{"plugins":[{"id":"textprobe","package":"textprobe","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"textprobe",
		"name":"Terminal","description":"the textprobe","contributes":{},"settings":[{"id":"main","label":"Main","description":"Sample page.","sections":[{"id":"s","label":"S","items":[{"component":"Segmented","label":"모양","key":"cursor.shape","values":[{"value":"bar","label":"bar"},{"value":"block","label":"block"}],"default":"bar"}]}]}]}}]}`})
	f.click("core.chrome.settings", "")
	if got := f.settingValues()["textprobe.cursor.shape"]; got != "block" {
		t.Fatalf("the setting is %v", got)
	}
}

func TestThePagesReceiveTheThemeAndTheMenuItsLanguage(t *testing.T) {
	f := opened(t)
	f.run("core.settings.theme", map[string]any{"name": "paper", "mode": "light"})
	var theme struct {
		Scheme string            `json:"scheme"`
		Tokens map[string]string `json:"tokens"`
	}
	if err := json.Unmarshal(f.host.theme, &theme); err != nil {
		t.Fatal(err)
	}
	if theme.Scheme != "light" || theme.Tokens["--bg"] == "" || theme.Tokens["--font"] == "" || !strings.HasSuffix(theme.Tokens["--r"], "px") {
		t.Fatalf("theme %+v", theme)
	}
	f.run("core.settings.change", map[string]any{"key": "language", "value": "ko"})
	if string(f.host.language) != `"ko"` {
		t.Fatalf("language %s", f.host.language)
	}
}

func TestEveryControlOfTheCardHasItsNameAndCommand(t *testing.T) {
	f := opened(t)
	for _, section := range []string{"look", "installed", "sets"} {
		f.run("core.settings-tab.nav", map[string]any{"page": section})
		var inCard []ui.ElementNode
		var walk func(nodes []ui.ElementNode)
		walk = func(nodes []ui.ElementNode) {
			for _, node := range nodes {
				if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == "core.settings-tab.pane" {
					inCard = node.Children
				}
				walk(node.Children)
			}
		}
		walk(f.tester.ElementTree())
		if unbound := workbench.Audit(inCard); len(unbound) != 0 {
			t.Fatalf("%s: unbound %+v", section, unbound)
		}
	}
}

func TestACommonSettingOutlivesTheOpenOfAProject(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"memorySaverDelay": 7}, "scope": "common"})
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	f.settle()
	value, err := f.shell.Registry().Read("core.settings")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var status struct {
		Values map[string]any `json:"values"`
	}
	if err := json.Unmarshal(encoded, &status); err != nil {
		t.Fatal(err)
	}
	if status.Values["memorySaverDelay"] != float64(7) {
		t.Fatalf("the setting is %v", status.Values["memorySaverDelay"])
	}
}

// The first focus of the settings tab is its card, so a key closes nothing that the user did not reach.
func TestEnterInAnOpenedSettingsTabClosesNothing(t *testing.T) {
	f := opened(t)
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if !f.modal().Open {
		t.Fatal("Enter closed the settings tab")
	}
}

// A dialog draws over a blurred workbench and tells the host, which blurs the documents. The debug view is such a dialog; the settings
// tab is a tab of the window and sets no background (docs/spec/settings.md).
func TestTheDebugViewSetsTheBackgroundOfTheWorkbench(t *testing.T) {
	f := newShell(t, acme())
	background := func() any { return status[map[string]any](t, f, "core.window.workbench")["background"] }
	if background() != false || len(f.host.backgrounds) != 0 {
		t.Fatalf("the background is %v and the host received %v before a dialog", background(), f.host.backgrounds)
	}
	f.click("core.chrome.settings", "")
	if background() != false || len(f.host.backgrounds) != 0 {
		t.Fatalf("the background is %v and the host received %v with the settings tab open", background(), f.host.backgrounds)
	}
	f.run("core.debug.open", nil)
	if background() != true || !slices.Equal(f.host.backgrounds, []bool{true}) {
		t.Fatalf("the background is %v and the host received %v with the debug view open", background(), f.host.backgrounds)
	}
	f.run("core.debug.close", nil)
	if background() != false || !slices.Equal(f.host.backgrounds, []bool{true, false}) {
		t.Fatalf("the background is %v and the host received %v after the debug view", background(), f.host.backgrounds)
	}
	// The radius is scrim-blur of the design, 3px (docs/spec/hosts.md#native-views).
	if !slices.Equal(f.host.radii, []float64{3, 3}) {
		t.Fatalf("the host received the radii %v", f.host.radii)
	}
}

// The scope segment and the group names of the settings tab are those of the page: the chosen scope is a segment of the Segmented with
// the chip-on fill over the page color and the other one has the page color, and a group name has the text color, the label of a
// section of the design (docs/spec/settings.md#page-head).
func TestTheScopeSegmentAndGroupsOfTheSettingsTabAreThoseOfThePage(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	bg, fg := themeToken(t, "midnight", "dark", "bg"), themeToken(t, "midnight", "dark", "fg")
	tab := f.box("core.settings-tab.scope", "scope:common")
	other := f.box("core.settings-tab.scope", "scope:project")
	// The padding of a segment at its start, inside its ring, holds no text.
	if got := f.pixelOf(other.X+3, other.Y+other.H/2); got != bg {
		t.Fatalf("the other scope has the fill %v, want the page color %v", got, bg)
	}
	if got := f.pixelOf(tab.X+3, tab.Y+tab.H/2); got == bg {
		t.Fatalf("the chosen scope has the page color %v, not the chip-on fill", got)
	}
	near := func(a, b uint8) bool { return int(a)-int(b) < 8 && int(b)-int(a) < 8 }
	// The group name of the first group, theme, is drawn below the preview of the cards, so its own bounds locate the text.
	content, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no content pane of the settings tab")
	}
	name, ok := labeledNode(content.Children, "테마")
	if !ok {
		t.Fatalf("no group 테마 in %q", f.tester.Texts())
	}
	for y := name.Bounds.Y; y < name.Bounds.Y+name.Bounds.H; y++ {
		for x := name.Bounds.X; x < name.Bounds.X+60; x++ {
			if got := f.pixelOf(x, y); near(got.R, fg.R) && near(got.G, fg.G) && near(got.B, fg.B) {
				return
			}
		}
	}
	t.Fatalf("no group name in the text color %v in the group 테마", fg)
}

// lastLineInk returns the width of the ink on the last line of the element of a text of two lines.
func lastLineInk(f *shellFixture, node ui.ElementNode) float32 {
	f.t.Helper()
	background := f.pixelOf(node.Bounds.X+node.Bounds.W-1, node.Bounds.Y+1)
	right := node.Bounds.X
	for x := node.Bounds.X; x < node.Bounds.X+node.Bounds.W; x++ {
		for y := node.Bounds.Y + node.Bounds.H/2; y < node.Bounds.Y+node.Bounds.H; y++ {
			if f.pixelOf(x, y) != background {
				right = x
			}
		}
	}
	return right - node.Bounds.X
}

// Korean breaks at the spaces, as body of the page does with word-break: keep-all: the sentence does not end in a line of one syllable, in
// the workbench and in what stands over it.
func TestKoreanTextBreaksAtTheSpaces(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	size, _ := declared.Metric("text-small-at-base")
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	// A narrow window gives the caption a pane that it fills in more than one line.
	f.tester.SetSize(520, 800)
	f.settle()
	const caption = "프로젝트를 여는 방식. 모든 프로젝트에 적용되며, 이미 열린 창은 그대로 둔다."
	node, ok := nodeLabeled(f.tester.ElementTree(), caption)
	if !ok {
		t.Fatalf("no caption in %q", f.tester.Texts())
	}
	if node.Bounds.H < 2*float32(size) {
		t.Fatalf("the caption is one line of %v", node.Bounds.H)
	}
	// The last word is five characters, and a break inside it leaves at most two.
	if ink := lastLineInk(f, node); ink < 3*float32(size) {
		t.Fatalf("the last line of the caption is %v wide: it broke inside a word", ink)
	}
}

// A focused slider takes the focus of a part, as input.set-range:focus-visible of the page draws it: the edge of rail around its track
// and the ring outside it, in place of the ring of the system (controlsSliderRange, docs/spec/components/controls.json).
func TestAFocusedSliderTakesThePartFocus(t *testing.T) {
	f := opened(t)
	// A ring of the system that the slider must not draw.
	system := ui.Color{R: 200, G: 30, B: 90, A: 255}
	f.tester.SetPreferences(ui.Preferences{DarkFocusRing: system})
	f.tester.Key(0, ui.KeyTab)
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.set", "index": sliderIndex(t, f)})
	f.settle()
	// The focus scrolled the slider into the pane.
	slider, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "gap")
	if !ok {
		t.Fatal("no slider of the gap")
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	focus := workbench.PartFocus(f.palette(), declared)
	edge := color.RGBA{focus.Edge.R, focus.Edge.G, focus.Edge.B, 255}
	track := slider.Bounds
	// The edge is the line of bw just outside the track, at the middle of its top side; the round ends of a track of set-range-r blend it.
	if got := f.pixelOf(track.X+track.W/2, track.Y-focus.EdgeWidth/2); got != edge {
		t.Fatalf("the edge above the track is %v, not the rail %v, around %+v", got, edge, track)
	}
	ring := color.RGBA{system.R, system.G, system.B, 255}
	if got := f.pixelOf(track.X+track.W/2, track.Y-focus.EdgeWidth-focus.Width/2); got == ring {
		t.Fatalf("the slider draws the ring of the system around %+v", track)
	}
}

// sliderIndex is the position of the slider of the gap among the elements of its name, in the order of the window.
func sliderIndex(t *testing.T, f *shellFixture) int {
	t.Helper()
	for index := 0; ; index++ {
		if node := positional(t, f.tester, "core.settings-tab.set", index); node.Role == ui.RoleSlider && node.Label == "gap" {
			return index
		}
	}
}

// switches lists the elements of the switches of a tree.
func switches(nodes []ui.ElementNode) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if node.Role == ui.RoleSwitch {
			found = append(found, node)
		}
		found = append(found, switches(node.Children)...)
	}
	return found
}

// A switch that the keyboard reached has the outline of the page inside its edge (button:focus-visible of app.css), read at the middle
// of its top and bottom edges, where the edge is straight.
func TestAFocusedSwitchHasTheOutlineOfThePage(t *testing.T) {
	f := opened(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	width, _ := declared.Metric("focus-outline")
	f.tester.SetSize(1200, 2400)
	f.settle()
	values := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	theme, err := catalog.Theme(values["theme"].(string))
	if err != nil {
		t.Fatal(err)
	}
	colors := theme.Dark
	if values["mode"] == "light" {
		colors = theme.Light
	}
	want := ui.Hex(colors["focus"])
	focus := color.RGBA{want.R, want.G, want.B, 255}
	inside := float32(width) / 2
	var seen []color.RGBA
	for range 60 {
		f.tester.Key(0, ui.KeyTab)
		f.settle()
		for _, node := range switches(f.tester.ElementTree()) {
			x := node.Bounds.X + node.Bounds.W/2
			top := f.pixelOf(x, node.Bounds.Y+inside)
			if top == focus && f.pixelOf(x, node.Bounds.Y+node.Bounds.H-inside) == focus {
				return
			}
			seen = append(seen, top)
		}
	}
	t.Fatalf("Tab reached no switch with the outline %v: %v", focus, seen[:min(len(seen), 8)])
}

// A select box that the keyboard reached draws the one focus of a part: a line of rail as wide as bw around its box, the first point
// outside it, over the field color inside (docs/spec/cases/part-focus.json, docs/spec/host-parity.md#components-from-one-spec), as the page
// draws .set-select:focus-visible with outline-offset 0. A box that holds no focus has no rail line there.
func TestAFocusedSelectBoxHasTheBorderOfThePage(t *testing.T) {
	f := opened(t)
	palette := f.palette()
	rail, inside := opaque(palette.Rail), opaque(palette.Bg)
	f.tester.Key(0, ui.KeyTab)
	f.settle()
	focused, others := 0, 0
	for index := range 3 {
		f.run("core.focus.set", map[string]any{"name": "core.settings-tab.choice", "index": index})
		f.settle()
		pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
		if !ok {
			t.Fatal("the settings pane is not drawn")
		}
		for _, node := range selectBoxes(f.tester.ElementTree()) {
			// A box that the pane scrolls out of its view draws nothing to measure.
			if node.Bounds.Y < pane.Bounds.Y || node.Bounds.Y+node.Bounds.H > pane.Bounds.Y+pane.Bounds.H {
				continue
			}
			y := node.Bounds.Y + node.Bounds.H/2
			edge, within := f.pixelOf(node.Bounds.X-.5, y), f.pixelOf(node.Bounds.X+1.5, y)
			if within != inside {
				t.Fatalf("the select box at %+v holds %v inside its border, not the field %v", node.Bounds, within, inside)
			}
			if edge == rail {
				focused++
			} else {
				others++
			}
		}
		if focused != index+1 {
			t.Fatalf("after the focus of the select %d, %d boxes draw the rail line %v, want %d", index, focused, rail, index+1)
		}
	}
	if others == 0 {
		t.Fatal("no select box without the focus was measured")
	}
}

// selectBoxes lists the elements of the select boxes of a tree, the boxes of the role combobox, as mygo gives the trigger of
// ui.SelectBase that role (docs/spec/host-parity.md#components-from-one-spec).
func selectBoxes(nodes []ui.ElementNode) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if node.Role == ui.RoleComboBox {
			found = append(found, node)
		}
		found = append(found, selectBoxes(node.Children)...)
	}
	return found
}

// The rows of Installed stand one under another, and the info button of each row stands in its row
// (docs/spec/settings.md#plugins).
func TestThePluginRowsStandOneUnderAnother(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	first := element(t, f.tester, "core.settings-tab.plugin", "plugin:acme")
	second := element(t, f.tester, "core.settings-tab.plugin", "plugin:plain")
	if second.Bounds.Y < first.Bounds.Y+first.Bounds.H {
		t.Fatalf("the rows stand at %+v and %+v", first.Bounds, second.Bounds)
	}
}

// plainLength is a declared length of a control without a look of its own.
func plainLength(t *testing.T, name string) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	value, err := strconv.ParseFloat(strings.TrimSuffix(declared.PlainControl(name), "px"), 32)
	if err != nil {
		t.Fatalf("%s: %v", name, err)
	}
	return float32(value)
}

// The search of the settings is the Search of the design (.c-search of the settings design): the box controlsSearchBox, field-h high with
// the edge border on the background, the search icon at its border and u-4 (9, the design's .c-search>.ico) and the text from the icon
// and u-3 after it (31), F1987-7.87.
func TestTheSearchOfTheSettingsIsTheFieldOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.search")
	if !ok {
		t.Fatalf("no search in %q", f.tester.Texts())
	}
	box := node.Bounds
	if want := inputHeight(t); box.H != want {
		t.Fatalf("the search is %v high, not %v", box.H, want)
	}
	palette := f.palette()
	opaque := func(c ui.Color) color.RGBA { return color.RGBA{c.R, c.G, c.B, 255} }
	bw := palette.BorderWidth
	if got, want := f.pixelOf(box.X+box.W/2, box.Y+bw/2), opaque(palette.Edge); got != want {
		t.Fatalf("the top border of the search is %v, not the edge %v", got, want)
	}
	fill := opaque(palette.Bg)
	if got := f.pixelOf(box.X+box.W/2, box.Y+bw+1); got != fill {
		t.Fatalf("the search is filled with %v, not the background %v", got, fill)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	length := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("no metric %s", name)
		}
		return float32(value)
	}
	size := length("set-menu-icon")
	x := bw + length("u-4")
	text := x + size + length("u-3")
	painted := func(from, to float32) bool {
		for at := box.X + from; at < box.X+to; at += .5 {
			for y := box.Y + box.H/2 - 2; y <= box.Y+box.H/2+2; y++ {
				if f.pixelOf(at, y) != fill {
					return true
				}
			}
		}
		return false
	}
	if !painted(x, x+size) {
		t.Fatal("the search has no search icon at its border and u-4")
	}
	if painted(x+size+.5, text) {
		t.Fatal("the text of the search begins before u-3 after the icon")
	}
	if !painted(text, text+size) {
		t.Fatal("the search has no placeholder u-3 after the icon")
	}
}

// A focused search has the focus look of .set-input: the rail border and, outside it, the ring of set-focus-ring in chip-on, the
// rail at the alpha step alpha-3 over what lies behind.
func TestAFocusedSearchHasTheRailBorderAndTheRing(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.search")
	if !ok {
		t.Fatalf("no search in %q", f.tester.Texts())
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	ring, _ := declared.Metric("set-focus-ring")
	// A chosen chip is the rail at the alpha step alpha-3 of the scale.
	share := declared.Scale.Steps(13, 10)["alpha-3"]
	palette := f.palette()
	x, top := node.Bounds.X+node.Bounds.W/2, node.Bounds.Y
	outside := top - float32(ring)/2
	behind := f.pixelOf(x, outside)
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.search", "index": 0})
	f.settle()
	if got, want := f.pixelOf(x, top+palette.BorderWidth/2), (color.RGBA{palette.Rail.R, palette.Rail.G, palette.Rail.B, 255}); got != want {
		t.Fatalf("the border of the focused search is %v, not the rail %v", got, want)
	}
	blend := func(a, b uint8) float64 { return float64(a)*share + float64(b)*(1-share) }
	got := f.pixelOf(x, outside)
	for i, pair := range [][3]float64{{float64(got.R), blend(palette.Rail.R, behind.R)}, {float64(got.G), blend(palette.Rail.G, behind.G)}, {float64(got.B), blend(palette.Rail.B, behind.B)}} {
		if math.Abs(pair[0]-pair[1]) > 2 {
			t.Fatalf("the ring outside the focused search is %v, not the rail at %v over %v (channel %d)", got, share, behind, i)
		}
	}
}

// inputHeight is the height of an input of the page: the field height of the declaration, 28 points. The line of the text inside the padding
// gave 28.85 points, which the specification does not allow (docs/spec/settings.md#controls).
func inputHeight(t *testing.T) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	field, ok := declared.Metric("field-h")
	if !ok {
		t.Fatal("no field height is declared")
	}
	return float32(field)
}

// The search of the page installed stands in the toolbar of the page, set-tool-search-w wide, whatever the border of the theme is
// (docs/spec/settings.md#plugins).
func TestTheSearchOfInstalledIsTheWidthOfTheToolbarSearch(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, _ := declared.Metric(name)
		return float32(value)
	}
	check := func(border float32) {
		t.Helper()
		node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.search")
		if !ok {
			t.Fatalf("no search in %q", f.tester.Texts())
		}
		want := metric("set-tool-search-w")
		if got := node.Bounds.W; got != want {
			t.Fatalf("with a border of %v the box of the search is %v wide, not %v", border, got, want)
		}
	}
	check(1)
	f.run("core.settings-tab.nav", map[string]string{"page": "look"})
	f.settle()
	f.click("core.settings-tab.theme", "theme:solar")
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	check(2)
}

// The browser empties a search on Escape and keeps it focused, as its input event tells the page. Escape closes no dialog.
func TestEscapeEmptiesTheSearchOfTheSettings(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.search", map[string]string{"query": "term"})
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.search", "index": 0})
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search", "")
	if !ok {
		t.Fatalf("no search in %q", f.tester.Texts())
	}
	f.tester.Key(0, ui.KeyEscape)
	f.settle()
	if got := f.modal().Query; got != "" {
		t.Fatalf("after Escape the query is %q", got)
	}
	if !f.tester.Focused(node.Label) {
		t.Fatal("Escape took the focus from the search")
	}
	f.tester.Key(0, ui.KeyEscape)
	f.settle()
	if !f.modal().Open {
		t.Fatal("Escape closed the settings")
	}
}

// The browser selects the text of a field that a script focuses for the first time, so the next key replaces it.
func TestTheFocusCommandSelectsTheTextOfAFieldNotYetFocused(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.search", map[string]string{"query": "term"})
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.search", "index": 0})
	f.settle()
	f.tester.Type("x")
	f.settle()
	if got := f.modal().Query; got != "x" {
		t.Fatalf("the key after the focus made the query %q", got)
	}
}

// The browser gives a field that had the focus its own selection back when a script focuses it again.
func TestTheFocusCommandKeepsTheSelectionOfAFieldThatHadTheFocus(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.search", map[string]string{"query": "term"})
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.search", "index": 0})
	f.settle()
	f.tester.Key(0, ui.KeyEnd)
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.filter", "index": 0})
	f.settle()
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.search", "index": 0})
	f.settle()
	f.tester.Type("x")
	f.settle()
	if got := f.modal().Query; got != "termx" {
		t.Fatalf("the key after the second focus made the query %q", got)
	}
}

// Tab selects the text of the field it reaches, whatever selection that field had.
func TestTabSelectsTheTextOfTheSearchItReaches(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.search", map[string]string{"query": "term"})
	f.settle()
	// The element before the search in the visual order is the last item of the nav, nav:browse (index 7 of core.settings-tab.nav,
	// the item before the content of the page in the design, docs/design/settings-projects-plugins.html).
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.nav", "index": 7})
	f.settle()
	f.tester.Key(0, ui.KeyTab)
	f.settle()
	f.tester.Type("x")
	f.settle()
	if got := f.modal().Query; got != "x" {
		t.Fatalf("the key after Tab made the query %q", got)
	}
}

// controlBackground is the declared background of a control without a look of its own.
func controlBackground(t *testing.T) color.RGBA {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	value := ui.Hex(declared.PlainControl("bg"))
	return color.RGBA{value.R, value.G, value.B, 255}
}

// The name of a group of settings is a heading of the page, so it is bold.
func TestTheNameOfASettingsGroupIsBold(t *testing.T) {
	f := opened(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	stack := catalog.Stack(status[map[string]any](t, f, "core.settings")["values"].(map[string]any)["font"].(string))
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	size, _ := declared.Metric("text-caption-at-base")
	tracking, _ := declared.Metric("section-tracking")
	rail, card := themeToken(t, "midnight", "dark", "rail"), themeToken(t, "midnight", "dark", "card")
	ink := func(drawn *image.RGBA) int {
		count := 0
		bounds := drawn.Bounds()
		for y := bounds.Min.Y; y < bounds.Max.Y; y++ {
			for x := bounds.Min.X; x < bounds.Max.X; x++ {
				at := drawn.RGBAAt(x, y)
				if int(at.B)-int(card.B) > int(rail.B-card.B)/2 {
					count++
				}
			}
		}
		return count
	}
	var line ui.Rect
	written := func(bold bool) int {
		tester := ui.NewTester(func(c *ui.Context) {
			ui.Box(c).Fill().Background(ui.Color{R: card.R, G: card.G, B: card.B, A: 255}).Children(func() {
				name := ui.Text(c, "테마").Font(stack).FontSize(float32(size)).LetterSpacing(float32(size * tracking)).
					TextColor(ui.Color{R: rail.R, G: rail.G, B: rail.B, A: 255})
				if bold {
					name.Bold()
				}
			})
		}, 200, 100)
		tester.Frame()
		line, _ = tester.Find("테마")
		return ink(tester.Image())
	}
	regular, bold := written(false), written(true)
	// The group holds the name as its label, so its rect starts with the line of the name.
	box, ok := f.tester.Find("테마")
	if !ok {
		t.Fatalf("the texts are %q", f.tester.Texts())
	}
	whole := f.tester.Image()
	scale := float32(whole.Bounds().Dx()) / 1200
	drawn := whole.SubImage(image.Rect(int(box.X*scale), int(box.Y*scale), int((box.X+line.W)*scale)+1, int((box.Y+line.H)*scale)+1)).(*image.RGBA)
	if regular >= bold {
		t.Fatalf("the reference has %d points of a regular name and %d of a bold one", regular, bold)
	}
	if got := ink(drawn); got < (regular+bold)/2 {
		t.Fatalf("the name has %d points of ink, a regular name %d and a bold one %d", got, regular, bold)
	}
}

// A select fills the control column of its row whatever its value, as `.select-field select` of the page has the width of its column
// and no minimum: the label of a long choice does not widen it.
func TestASelectWithALongChoiceKeepsTheWidthOfItsColumn(t *testing.T) {
	f := opened(t)
	f.run("core.settings.sets.update", map[string]any{"id": "set-1", "title": strings.Repeat("세트이름", 10)})
	f.run("core.settings.link", map[string]any{"place": "left", "plugin": nil, "set": "set-1", "scope": "common"})
	f.run("core.settings-tab.nav", map[string]string{"page": "workspace"})
	f.settle()
	long, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.link", "link:left:")
	short, found := exposedNode(f.tester.ElementTree(), "core.settings-tab.link", "link:right:")
	if !ok || !found {
		t.Fatalf("the selects are not drawn in %q", f.tester.Texts())
	}
	if long.Bounds.X != short.Bounds.X || long.Bounds.W != short.Bounds.W {
		t.Fatalf("the select of a long choice stands at %+v, the select of a short one at %+v", long.Bounds, short.Bounds)
	}
	// The text field of the title (.text-field, width:100% and min-width:0) fills the value column of its line of the set editor, which
	// takes the rest of the line (settingsSetEditorValue of docs/spec/components/settings.json, .set-edit__value): a long title keeps the
	// box of a short one. The layout of the edited set is a segment for its two values (docs/spec/settings.md#controls), so it is not
	// measured against the column.
	titleOf := func(name string) ui.Rect {
		t.Helper()
		f.run("core.settings.sets.update", map[string]any{"id": "set-1", "title": name})
		f.run("core.settings-tab.nav", map[string]string{"page": "sets"})
		f.run("core.settings-tab.edit", map[string]any{"set": "set-1"})
		f.settle()
		title, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set-title", "title:set-1")
		_, found := exposedNode(f.tester.ElementTree(), "core.settings-tab.layout", "layout:set-1:list")
		if !ok || !found {
			t.Fatalf("the set editor is not drawn in %q", f.tester.Texts())
		}
		return ui.Rect{X: title.Bounds.X, Y: title.Bounds.Y, W: title.Bounds.W, H: title.Bounds.H}
	}
	longTitle, shortTitle := titleOf(strings.Repeat("세트이름", 10)), titleOf("세트")
	if longTitle.X != shortTitle.X || longTitle.W != shortTitle.W {
		t.Fatalf("the title field of a long title stands at %+v, of a short one at %+v", longTitle, shortTitle)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	areaW, _ := declared.Metric("set-control-w")
	// The select of a side row is sized to its options as the web grid .set-side does, so the control of a standard row on the workspace
	// page is measured: it stands in the control column of set-control-w (docs/spec/settings.md#rows).
	f.run("core.settings-tab.nav", map[string]string{"page": "workspace"})
	f.settle()
	choice, found := exposedNode(f.tester.ElementTree(), "core.settings-tab.choice", "projectTabs")
	if !found {
		t.Fatalf("the project tab choice is not drawn in %q", f.tester.Texts())
	}
	if choice.Bounds.W != float32(areaW) {
		t.Fatalf("the choice of a standard row stands at %+v, not the control column of width %v", choice.Bounds, areaW)
	}
}

// The sidebar list is one group of four rows, one per side in the order of sidebarOrder, each with its number, its name, its set select,
// its switch and its ↑ and ↓ (docs/spec/settings.md#pages). The first row has no enabled ↑ and the last row no enabled ↓, and the
// caption of the shortcuts stands below the list in a fixed order.
func TestTheSidebarListIsOneGroupOfFourRowsInTheOrderOfSidebarOrder(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	shown := f.modal()
	if got := shown.keys("core.settings-tab.side"); !slices.Equal(got, []string{"left", "right", "top", "bottom"}) {
		t.Fatalf("the switches of the sides are %q", got)
	}
	if got := shown.keys("core.settings-tab.link"); !slices.Equal(got, []string{"link:left:", "link:right:", "link:top:", "link:bottom:"}) {
		t.Fatalf("the set selects are %q", got)
	}
	// The order buttons report the key sidebarOrder, ↑ then ↓ of each row, so the button of a row and a direction is the one at its place.
	disabled := func(name, item string) bool {
		t.Helper()
		var row int
		var direction string
		if _, err := fmt.Sscanf(strings.ReplaceAll(item, ":", " "), "order sidebarOrder %d %s", &row, &direction); err != nil {
			t.Fatalf("the item %s is not an order button: %v", item, err)
		}
		want := 2 * row
		if direction == "down" {
			want++
		}
		for _, control := range shown.Controls {
			if control.Name == name && control.Key != nil && *control.Key == "sidebarOrder" && control.Index == want {
				return control.Disabled
			}
		}
		t.Fatalf("no control %s %s", name, item)
		return false
	}
	if !disabled("core.settings-tab.order", "order:sidebarOrder:0:up") || disabled("core.settings-tab.order", "order:sidebarOrder:0:down") {
		t.Error("the first row has an enabled ↑ or a disabled ↓")
	}
	if disabled("core.settings-tab.order", "order:sidebarOrder:3:up") || !disabled("core.settings-tab.order", "order:sidebarOrder:3:down") {
		t.Error("the last row has a disabled ↑ or an enabled ↓")
	}
	// The rows of the list show their number and name in turn; the choices Left and Top of the project tab position stand in another group.
	// The texts are the labels of the frame in order, less the label of each side row: a side row is a list item labelled by its side
	// name (settingsSideRow), and that label is no shown text.
	rowsShown := func(want []string) {
		t.Helper()
		var texts []string
		var walk func(nodes []ui.ElementNode)
		walk = func(nodes []ui.ElementNode) {
			for _, node := range nodes {
				if exposed, ok := node.Key.(workbench.Exposed); !ok || exposed.Name != "core.settings-tab.side-row" {
					if node.Label != "" && (len(node.Children) == 0 || node.Role == ui.RoleHeading || node.Role == ui.RoleParagraph) {
						texts = append(texts, node.Label)
					}
				}
				walk(node.Children)
			}
		}
		walk(f.tester.ElementTree())
		start := slices.Index(texts, "사이드바")
		end := slices.Index(texts, "사이드바 크기")
		if start < 0 || end < start {
			t.Fatalf("no group 사이드바 before 사이드바 크기 in %q", texts)
		}
		var rows []string
		for _, text := range texts[start:end] {
			if slices.Contains([]string{"1", "2", "3", "4", "왼쪽", "오른쪽", "위", "아래"}, text) {
				rows = append(rows, text)
			}
		}
		if !slices.Equal(rows, want) {
			t.Fatalf("the rows show %q, want %q", rows, want)
		}
	}
	rowsShown([]string{"1", "왼쪽", "2", "오른쪽", "3", "위", "4", "아래"})
	// A new sidebarOrder moves the rows, their switches and their order buttons with it.
	f.run("core.settings.change", map[string]any{"key": "sidebarOrder", "value": []string{"top", "left", "bottom", "right"}, "scope": "common"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	rowsShown([]string{"1", "위", "2", "왼쪽", "3", "아래", "4", "오른쪽"})
	if got := f.modal().keys("core.settings-tab.side"); !slices.Equal(got, []string{"top", "left", "bottom", "right"}) {
		t.Fatalf("after the new order the switches of the sides are %q", got)
	}
	if !disabled("core.settings-tab.order", "order:sidebarOrder:0:up") || disabled("core.settings-tab.order", "order:sidebarOrder:0:down") {
		t.Error("after the new order the first row has an enabled ↑ or a disabled ↓")
	}
}

// Each setting form has exactly one control of the form (docs/spec/settings.md#controls): a switch, a segment for two or three listed
// values, a select for more, a slider for a continuous integer and a stepper for a small one. A segment shows one button per value
// and a stepper the buttons up and down, under the setting key; a switch, a select and a slider show no such buttons.
func TestTheLookAndBehaviorPagesDrawEachFormWithItsOneControl(t *testing.T) {
	f := opened(t)
	pages := []struct {
		page  string
		forms []struct{ key, name, kind string }
	}{
		{"look", []struct{ key, name, kind string }{
			{"mode", "core.settings-tab.choice", "select"}, {"gap", "core.settings-tab.set", "slider"}, {"radius", "core.settings-tab.set", "slider"},
			{"font", "core.settings-tab.choice", "select"}, {"size", "core.settings-tab.step", "stepper"}, {"textSize", "core.settings-tab.choice", "select"},
			{"focusInd", "core.settings-tab.choice", "segment"}, {"fullRule", "core.settings-tab.choice", "segment"}, {"dim", "core.settings-tab.set", "switch"}}},
		{"behavior", []struct{ key, name, kind string }{
			{"language", "core.settings-tab.choice", "select"},
			{"viewProcess", "core.settings-tab.choice", "segment"}, {"memorySaver", "core.settings-tab.set", "switch"},
			{"memorySaverDelay", "core.settings-tab.set", "slider"}, {"autoDismissProblemToasts", "core.settings-tab.set", "switch"},
			{"problemToastDismissSeconds", "core.settings-tab.step", "stepper"}}},
	}
	// The first value of a segment, which its button names.
	first := map[string]string{"mode": "dark", "focusInd": "border", "fullRule": "under", "language": "auto", "viewProcess": "plugin"}
	for _, page := range pages {
		f.run("core.settings-tab.nav", map[string]any{"page": page.page})
		for _, form := range page.forms {
			var found []string
			for _, control := range f.modal().Controls {
				if control.Key != nil && *control.Key == form.key {
					found = append(found, control.Name)
				}
			}
			// A segment is its box and one choice entry per value; a Slider lists its number box before the control and value field, as the
			// Number component of the design declares the box around its value (docs/spec/settings.md#controls).
			parts := map[string][]string{"select": {"core.settings-tab.select-value"},
				"stepper": {"core.settings-tab.stepper", "core.settings-tab.number-value"}}
			want := append([]string{form.name}, parts[form.kind]...)
			if form.kind == "slider" {
				want = []string{"core.settings-tab.number-box", form.name, "core.settings-tab.number-value"}
			}
			ok := slices.Equal(found, want)
			if form.kind == "segment" {
				ok = len(found) >= 3 && found[0] == "core.settings-tab.segmented"
				for _, name := range found[1:] {
					ok = ok && name == form.name
				}
			}
			if !ok {
				t.Errorf("%s: %s has the controls %q, want one %s, or a segmented box and its choices", page.page, form.key, found, form.name)
			}
			switch form.kind {
			case "segment":
				if !f.has(form.name, form.key+":"+first[form.key]) {
					t.Errorf("%s is not drawn as a segment: no button %s:%s", form.key, form.key, first[form.key])
				}
			case "stepper":
				if !f.has(form.name, form.key+":up") || !f.has(form.name, form.key+":down") {
					t.Errorf("%s is not drawn as a stepper: no buttons up and down", form.key)
				}
			case "slider", "switch", "select":
				if f.has(form.name, form.key+":up") || f.has(form.name, form.key+":down") {
					t.Errorf("%s is drawn with stepper buttons, want a %s", form.key, form.kind)
				}
			}
		}
	}
}

// The page Behavior draws no card arrangement, because the design shows none (docs/spec/settings.md#behavior).
func TestBehaviorPageDrawsNoCardArrangement(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	for _, control := range f.modal().Controls {
		if control.Key != nil && *control.Key == "cardArrange" {
			t.Fatalf("the page behavior draws the card arrangement %+v", control)
		}
	}
}

// Scrolling the tab redraws the tab content and nothing else: every frame of the scroll changes no more pixels than the content area of
// the tab, and the shadow of the card no longer reaches past it (docs/spec/settings.md#rows, docs/spec/settings.md#status).
// The wheel over the content changes only pixels of the tab content. The pixels of each scroll step are compared with the pixels before
// the step. The renderer draws the whole window when the damage of a frame covers half of it or more (internal/raster Renderer.whole),
// so the recorded damage of a scroll step is the whole window, and the pixels outside the content are drawn again with the same values.
func TestScrollingTheSettingsTabRedrawsOnlyTheTabContent(t *testing.T) {
	const width, height = 1200, 500
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	// A short window makes the content of the look page overflow the content area.
	f.tester.SetSize(width, height)
	f.settle()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatalf("no content pane in %q", f.tester.Texts())
	}
	scale := float32(f.tester.Image().Bounds().Dx()) / width
	// A pixel is inside when it overlaps the content area: the head has the height of its text, so the edge of the area can cross a
	// pixel, which then shows the content that scrolls under it.
	inside := func(px, py int) bool {
		x, y := float32(px)/scale, float32(py)/scale
		return x+1/scale > pane.Bounds.X && x < pane.Bounds.X+pane.Bounds.W && y+1/scale > pane.Bounds.Y && y < pane.Bounds.Y+pane.Bounds.H
	}
	// changed counts the pixels that differ between two images, inside and outside the content area.
	changed := func(before, after *image.RGBA) (int, int) {
		inner, outer := 0, 0
		bounds := after.Bounds()
		for py := bounds.Min.Y; py < bounds.Max.Y; py++ {
			for px := bounds.Min.X; px < bounds.Max.X; px++ {
				if before.RGBAAt(px, py) == after.RGBAAt(px, py) {
					continue
				}
				if inside(px, py) {
					inner++
				} else {
					outer++
				}
			}
		}
		return inner, outer
	}
	x, y := float32(pane.Bounds.X+pane.Bounds.W/2), float32(pane.Bounds.Y+pane.Bounds.H/2)
	f.tester.Move(x, y)
	before := cloneImage(f.tester.Image())
	inner, outer := 0, 0
	for range 6 {
		f.tester.Wheel(x, y, 0, 48)
		f.tester.Advance(20 * time.Millisecond)
		after := cloneImage(f.tester.Image())
		i, o := changed(before, after)
		inner, outer = inner+i, outer+o
		before = after
	}
	f.settle()
	i, o := changed(before, f.tester.Image())
	inner, outer = inner+i, outer+o
	if f.modal().Scroll <= 0 {
		t.Fatalf("the wheel did not scroll the content: %+v", pane.Bounds)
	}
	if inner == 0 {
		t.Fatal("the scroll changed no pixel of the content")
	}
	if outer != 0 {
		t.Errorf("the scroll changed %d pixels outside the content area %+v", outer, pane.Bounds)
	}
}

// cloneImage copies the pixels of an image, so that a later frame does not change the copy.
func cloneImage(src *image.RGBA) *image.RGBA {
	return &image.RGBA{Pix: slices.Clone(src.Pix), Stride: src.Stride, Rect: src.Rect}
}

// Each row has its control area of 260 points at the end of the box of its section, which starts at the same x in every row: the
// control of a row starts in that area and ends inside it (docs/spec/settings.md#rows).
func TestEveryRowsControlStandsInTheControlArea(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-pad-x")
	areaW, _ := declared.Metric("set-control-w")
	rowPadX, _ := declared.Metric("set-row-pad-x")
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatalf("no pane in %q", f.tester.Texts())
	}
	// The area is computed from the pane width less the edge and the row padding of the box, so every control of every row starts at the same x.
	start := pane.Bounds.X + pane.Bounds.W - float32(padX) - f.palette().BorderWidth - float32(rowPadX) - float32(areaW)
	checked := 0
	for _, probe := range []struct{ name, item string }{
		{"core.settings-tab.set", "autoDismissProblemToasts"},
		{"core.settings-tab.set", "memorySaver"},
		{"core.settings-tab.choice", "language"},
		{"core.settings-tab.choice", "viewProcess:plugin"},
	} {
		node, ok := exposedNode(f.tester.ElementTree(), probe.name, probe.item)
		if !ok {
			t.Fatalf("no control %s %s in %q", probe.name, probe.item, f.tester.Texts())
		}
		checked++
		if node.Bounds.X < start-0.5 || node.Bounds.X+node.Bounds.W > start+float32(areaW)+0.5 {
			t.Errorf("the control %s %s spans %v to %v, outside the control area %v to %v", probe.name, probe.item,
				node.Bounds.X, node.Bounds.X+node.Bounds.W, start, start+float32(areaW))
		}
	}
	if checked == 0 {
		t.Fatal("no control was checked")
	}
}

// A setting that depends on a parent is indented under it, and is disabled while the parent is off: memorySaverDelay depends on
// memorySaver, and problemToastDismissSeconds on autoDismissProblemToasts (docs/spec/settings.md#dependency-and-validation-rules). A
// disabled control takes no press and no step, so its element reports no action.
func TestTheDependentRowsAreIndentedAndDisabledWhileTheirParentIsOff(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	indent, ok := declared.Metric("u-6")
	if !ok {
		t.Fatal("no metric u-6")
	}
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	actions := func(name, item string) ui.Actions {
		t.Helper()
		node, ok := exposedNode(f.tester.ElementTree(), name, item)
		if !ok {
			t.Fatalf("no element %s %s in %q", name, item, f.tester.Texts())
		}
		return node.Actions
	}
	labelX := func(text string) float32 {
		t.Helper()
		rect, ok := f.tester.Find(text)
		if !ok {
			t.Fatalf("no label %s in %q", text, f.tester.Texts())
		}
		return rect.X
	}
	for _, pair := range [][2]string{{"메모리 절약", "숨긴 뒤 내리기까지"}, {"오류·경고 자동 닫힘", "닫힐 때까지"}} {
		if got := labelX(pair[1]) - labelX(pair[0]); got < float32(indent)-0.5 {
			t.Errorf("the row %s is %v points right of its parent %s, not indented by %v", pair[1], got, pair[0], indent)
		}
	}
	// The defaults: memorySaver is on and autoDismissProblemToasts is off.
	if actions("core.settings-tab.set", "memorySaverDelay")&ui.ActionIncrement == 0 {
		t.Error("the delay of the memory saver is disabled while memorySaver is on")
	}
	if actions("core.settings-tab.step", "problemToastDismissSeconds:up")&ui.ActionPress != 0 {
		t.Error("the dismissal stepper takes a press while autoDismissProblemToasts is off")
	}
	f.click("core.settings-tab.set", "memorySaver")
	if actions("core.settings-tab.set", "memorySaverDelay")&ui.ActionIncrement != 0 {
		t.Error("the delay of the memory saver still takes steps while memorySaver is off")
	}
	if actions("core.settings-tab.set", "memorySaver")&ui.ActionPress == 0 {
		t.Error("the parent switch memorySaver is disabled")
	}
	f.click("core.settings-tab.set", "autoDismissProblemToasts")
	if actions("core.settings-tab.step", "problemToastDismissSeconds:up")&ui.ActionPress == 0 {
		t.Error("the dismissal stepper is disabled while autoDismissProblemToasts is on")
	}
	f.click("core.settings-tab.set", "autoDismissProblemToasts")
	if actions("core.settings-tab.step", "problemToastDismissSeconds:up")&ui.ActionPress != 0 {
		t.Error("the dismissal stepper takes a press after autoDismissProblemToasts is switched off")
	}
}

// The buttons of the sidebar order stand in the control area of 260 points like the controls of every row, which starts at the same x
// in each row of the pane (docs/spec/settings.md#pages and #performance). The value name of a row stands in that area too.
func TestTheSidebarOrderButtonsStandInTheControlArea(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-pad-x")
	areaW, _ := declared.Metric("set-control-w")
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatalf("no pane in %q", f.tester.Texts())
	}
	start := pane.Bounds.X + pane.Bounds.W - float32(padX) - float32(areaW)
	for _, item := range []string{"order:sidebarOrder:0:down", "order:sidebarOrder:1:up", "order:sidebarOrder:1:down",
		"order:sidebarOrder:2:up", "order:sidebarOrder:2:down", "order:sidebarOrder:3:up"} {
		node := element(t, f.tester, "core.settings-tab.order", item)
		if node.Bounds.X < start-0.5 || node.Bounds.X+node.Bounds.W > start+float32(areaW)+0.5 {
			t.Errorf("the order button %s spans %v to %v, outside the control area %v to %v", item,
				node.Bounds.X, node.Bounds.X+node.Bounds.W, start, start+float32(areaW))
		}
	}
}

// The balance button draws the icon of the arrangement that its command runs: layout-grid for even, columns-3 for resize
// (docs/spec/settings.md#controls).
func TestTheBalanceButtonDrawsTheIconOfItsArrangement(t *testing.T) {
	if got := workbench.BalanceIcon("even"); got != "layout-grid" {
		t.Fatalf("even draws %q", got)
	}
	if got := workbench.BalanceIcon("resize"); got != "columns-3" {
		t.Fatalf("resize draws %q", got)
	}
}

func TestNotificationSettingsEditAndPersistToastDismissal(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	const dismiss, seconds = "autoDismissProblemToasts", "problemToastDismissSeconds"
	if !f.tester.HasText("오류·경고 자동 닫힘") || !f.tester.HasText("닫힐 때까지") || !f.tester.HasText("초") {
		t.Error("the notifications group has no automatic-dismissal label") // The label is the one of docs/spec/notifications.md#settings.
	}
	controls := map[string]string{}
	for _, control := range f.modal().Controls {
		// The box of the Number holds its buttons and its field and runs no command itself (docs/spec/settings.md#controls).
		if control.Key == nil || (*control.Key != dismiss && *control.Key != seconds) || control.Name == "core.settings-tab.stepper" {
			continue
		}
		if control.Command == nil || control.Command.Name != "core.settings.change" || control.Command.Params["scope"] != "common" {
			t.Errorf("the control %s does not declare a common settings change: %+v", *control.Key, control.Command)
		}
		if *control.Key == dismiss && (control.On == nil || *control.On) {
			t.Errorf("the default switch state is %v", control.On)
		}
		if control.Value != nil {
			controls[*control.Key] = *control.Value
		}
		if control.Name == "core.settings-tab.set" && *control.Key == dismiss && control.On != nil {
			controls[dismiss] = strconv.FormatBool(*control.On)
		}
	}
	if controls[dismiss] != "false" || controls[seconds] != "5" {
		t.Fatalf("the default toast controls are %+v", controls)
	}

	writes := len(f.host.settings)
	// The stepper is disabled while autoDismissProblemToasts is off (docs/spec/settings.md#dependency-and-validation-rules), so the switch
	// turns on first.
	f.click("core.settings-tab.set", dismiss)
	if value := f.settingValues()[dismiss]; value != true {
		t.Fatalf("the enable switch changed its setting to %v", value)
	}
	// The stepper runs core.settings.change with the value one second higher (docs/spec/settings.md#controls).
	f.click("core.settings-tab.step", seconds+":up")
	if value := f.settingValues()[seconds]; value != 6.0 {
		t.Fatalf("the stepper changed its setting to %v", value)
	}
	if patches := f.host.settings[writes:]; len(patches) != 2 ||
		patches[0]["patch"].(map[string]any)[dismiss] != true || patches[1]["patch"].(map[string]any)[seconds] != 6.0 {
		t.Fatalf("the native toast controls wrote %+v", patches)
	}
}

// The settings model is built when an input changes and not per frame: a frame that follows no change builds nothing, and a change
// of the shown page builds the model once for the change (docs/spec/settings.md#performance).
func TestTheSettingsModelIsBuiltOnlyWhenAnInputChanges(t *testing.T) {
	f := newShell(t, acme())
	f.click("core.chrome.settings", "")
	f.settle()
	before := f.shell.SettingsModelBuilds()
	for range 10 {
		f.settle()
	}
	if built := f.shell.SettingsModelBuilds() - before; built != 0 {
		t.Fatalf("ten frames without a change built the settings model %d times", built)
	}
	f.click("core.settings-tab.nav", "nav:behavior")
	f.settle()
	changed := f.shell.SettingsModelBuilds() - before
	if changed != 1 {
		t.Fatalf("a change of the shown page built the settings model %d times, not once", changed)
	}
	for range 10 {
		f.settle()
	}
	if built := f.shell.SettingsModelBuilds() - before - changed; built != 0 {
		t.Fatalf("ten frames after the change built the settings model %d times", built)
	}
}

// A setting change builds the settings model once: the change of the value and the answer of its write are one change for the model.
func TestASettingChangeBuildsTheSettingsModelOnce(t *testing.T) {
	f := newShell(t, acme())
	f.click("core.chrome.settings", "")
	f.settle()
	f.click("core.settings-tab.nav", "nav:behavior")
	f.settle()
	before := f.shell.SettingsModelBuilds()
	f.click("core.settings-tab.set", "memorySaver")
	f.settle()
	if built := f.shell.SettingsModelBuilds() - before; built != 1 {
		t.Fatalf("a setting change built the settings model %d times, not once", built)
	}
	before = f.shell.SettingsModelBuilds()
	for range 10 {
		f.settle()
	}
	if built := f.shell.SettingsModelBuilds() - before; built != 0 {
		t.Fatalf("ten frames after the setting change built the settings model %d times", built)
	}
}

// Frames without a change build nothing on any page, also while an application update is available.
func TestTheIdleSettingsFramesBuildNothingOnEveryPage(t *testing.T) {
	stored := acme()
	stored.appUpdate = map[string]any{"version": "1.0.0", "available": map[string]any{"version": "2.0.0",
		"release": map[string]string{"url": "https://h/o/r/releases/download/v2/x.zip", "sha256": strings.Repeat("0", 64)}}}
	f := newShell(t, stored)
	f.click("core.chrome.settings", "")
	f.settle()
	for _, page := range []string{"look", "workspace", "sets", "behavior", "agents", "diag", "installed", "browse"} {
		f.click("core.settings-tab.nav", "nav:"+page)
		f.settle()
		before := f.shell.SettingsModelBuilds()
		for range 10 {
			f.settle()
		}
		if built := f.shell.SettingsModelBuilds() - before; built != 0 {
			t.Fatalf("page %s: ten frames without a change built the settings model %d times", page, built)
		}
	}
}

// An application update state change builds the settings model once, and the frames after it build nothing.
func TestAnUpdateStateChangeBuildsTheSettingsModelOnce(t *testing.T) {
	f, stored := updateShell(t, "")
	f.click("core.chrome.settings", "")
	f.settle()
	f.click("core.settings-tab.nav", "nav:installed")
	f.settle()
	stored.appUpdate = map[string]any{"version": "1.0.0", "available": map[string]any{"version": "2.0.0",
		"release": map[string]string{"url": appRelease, "sha256": strings.Repeat("0", 64)}}}
	before := f.shell.SettingsModelBuilds()
	answered := false
	f.shell.Registry().RunLater("core.plugins.registry", json.RawMessage(`{"index":"file:///index.json"}`), func(_ any, err error) {
		if err != nil {
			t.Errorf("core.plugins.registry failed: %v", err)
		}
		answered = true
	})
	f.settle()
	if !answered {
		t.Fatal("core.plugins.registry did not answer")
	}
	if built := f.shell.SettingsModelBuilds() - before; built != 1 {
		t.Fatalf("an application update state change built the settings model %d times, not once", built)
	}
	before = f.shell.SettingsModelBuilds()
	for range 10 {
		f.settle()
	}
	if built := f.shell.SettingsModelBuilds() - before; built != 0 {
		t.Fatalf("ten frames after the update state change built the settings model %d times", built)
	}
}

// A setting write that the host refuses builds the settings model twice: once for the changed value, and once for the stored value that
// the refusal restores, because those are the two states that the control shows.
func TestAFailedSettingWriteBuildsTheSettingsModelForTheChangeAndItsRestore(t *testing.T) {
	stored := acme()
	f := newShell(t, stored)
	f.click("core.chrome.settings", "")
	f.settle()
	f.click("core.settings-tab.nav", "nav:behavior")
	f.settle()
	stored.failing = map[string]error{"workspace": errors.New("the configuration directory is read-only")}
	before := f.shell.SettingsModelBuilds()
	f.clickQuiet("core.settings-tab.set", "memorySaver")
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.tester.Frame()
	if built := f.shell.SettingsModelBuilds() - before; built != 2 {
		t.Fatalf("a failed setting write built the settings model %d times, not twice (the change and its restore)", built)
	}
	before = f.shell.SettingsModelBuilds()
	for range 10 {
		f.tester.Frame()
	}
	if built := f.shell.SettingsModelBuilds() - before; built != 0 {
		t.Fatalf("ten frames after the failed write built the settings model %d times", built)
	}
}

// A setting write that the host refuses restores the stored value in the store and the control, and shows its error once.
func TestAFailedSettingWriteRestoresTheValueAndShowsItsErrorOnce(t *testing.T) {
	stored := acme()
	f := newShell(t, stored)
	f.click("core.chrome.settings", "")
	f.settle()
	f.click("core.settings-tab.nav", "nav:behavior")
	f.settle()
	if value := f.settingValues()["memorySaver"]; value != true {
		t.Fatalf("the stored value is %v before the write, not true", value)
	}
	stored.failing = map[string]error{"workspace": errors.New("the configuration directory is read-only")}
	f.clickQuiet("core.settings-tab.set", "memorySaver")
	f.pending.drain(f.t)
	f.tester.Frame()
	f.pending.drain(f.t)
	f.tester.Frame()
	if value := f.settingValues()["memorySaver"]; value != true {
		t.Fatalf("the control shows %v after the host refused the write, not the stored true", value)
	}
	if shown := f.shownErrors(); len(shown) != 1 || !strings.Contains(shown[0], "the configuration directory is read-only") {
		t.Fatalf("the shell showed %q, not one error with the host text", shown)
	}
}

// A stored first width outside the range from the minimum to the maximum shows its line and the Fit to range button, which runs
// core.settings.change with the width cut to the range (docs/spec/settings.md#pages).
func TestAFirstWidthOutsideTheRangeShowsItsLineAndTheFixButton(t *testing.T) {
	h := acme()
	h.common["sidebarMinWidth"], h.common["sidebarMaxWidth"], h.common["sidebarWidth"] = 300.0, 500.0, 200.0
	f := newShell(t, h)
	f.run("core.settings.open", nil)
	// The line is an error of the tab, so the press and the draw that show it are quiet: the error display records it.
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "workspace"})
	if !f.has("core.settings-tab.fix", "") || !f.tester.HasText("처음 폭 200pt가 범위 300–500pt 밖이다.") {
		t.Fatalf("the line and the fix button are not drawn: %q", f.tester.Texts())
	}
	// The fix button lies below the frame of the default size, so the pane scrolls it into view as a person would.
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no pane of the settings tab")
	}
	fix, _ := exposedNode(f.tester.ElementTree(), "core.settings-tab.fix", "")
	for i := 0; i < 10 && fix.Bounds.Y+fix.Bounds.H > pane.Bounds.Y+pane.Bounds.H; i++ {
		f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, 200)
		f.tester.Frame()
		fix, _ = exposedNode(f.tester.ElementTree(), "core.settings-tab.fix", "")
	}
	if fix.Bounds.Y+fix.Bounds.H > pane.Bounds.Y+pane.Bounds.H {
		t.Fatalf("the fix button at y %v stays below the pane, which ends at %v", fix.Bounds.Y, pane.Bounds.Y+pane.Bounds.H)
	}
	f.clickQuiet("core.settings-tab.fix", "")
	values := status[struct {
		Values map[string]any `json:"values"`
	}](t, f, "core.settings")
	if values.Values["sidebarWidth"] != float64(300) {
		t.Fatalf("the fix leaves sidebarWidth at %v, want 300", values.Values["sidebarWidth"])
	}
}

// A reset of the project links is refused when the project sets lack the set that a common link names: the check of the store refuses
// the change, the refusal goes through the error display, and the project link stays (docs/spec/settings.md#stored-sets-and-links).
func TestAProjectResetOfLinksIsRefusedWhenTheProjectSetsLackACommonLinkSet(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	sets := []any{map[string]any{"id": "set-p", "title": "프로젝트", "sections": []any{"acme.files"}, "layout": "list"}}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sets": sets, "links": []any{map[string]any{"place": "left", "plugin": nil, "set": "set-p"}}}, "scope": "project"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	refusal := shownRecord{"workbench", "settings: a left link requires a known set"}
	f.declared = append(f.declared, refusal)
	f.click("core.settings-tab.reset", "reset:links")
	if got := f.shownRecords(); !slices.Equal(got, []shownRecord{refusal}) {
		t.Fatalf("the refusal shows %v, want %v", got, []shownRecord{refusal})
	}
	if got := f.modal().keys("core.settings-tab.reset"); !slices.Equal(got, []string{"reset:links"}) {
		t.Fatalf("after the refusal the marks are %q, want the project link still overridden", got)
	}
}
