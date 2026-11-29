package workbench_test

import (
	"encoding/json"
	"fmt"
	"maps"
	"reflect"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// saved is one write of the settings to the host.
type saved struct {
	project string
	patch   map[string]any
	remove  []string
}

func settingsStore(t *testing.T, writes *[]saved, definitions ...workbench.SettingDefinition) *workbench.SettingsStore {
	t.Helper()
	store, err := workbench.NewSettingsStore(embeddedCatalog(t), definitions, func(project string, patch map[string]any, remove []string, restore func()) {
		*writes = append(*writes, saved{project, patch, remove})
	})
	if err != nil {
		t.Fatal(err)
	}
	return store
}

func TestTheSettingsAreTheDefaultsTheCommonValuesAndTheProjectOverrides(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(map[string]any{"mode": "light", "gap": 8.0}, map[string]any{"gap": 12.0}, "prj-a"); err != nil {
		t.Fatal(err)
	}
	values := store.Status().Values
	if values["theme"] != "midnight" || values["mode"] != "light" || values["gap"] != 12.0 || values["font"] != "mono-system" {
		t.Fatalf("effective values %v", values)
	}
	for key, value := range values {
		if !reflect.DeepEqual(store.Value(key), value) {
			t.Fatalf("value of %s %v, want %v", key, store.Value(key), value)
		}
	}
	if store.Scoped("gap", "common") != 8.0 || store.Scoped("gap", "project") != 12.0 {
		t.Fatalf("the scoped gap is %v and %v", store.Scoped("gap", "common"), store.Scoped("gap", "project"))
	}
	if !store.Overridden("gap") || store.Overridden("mode") {
		t.Fatal("the override of the project is not the gap alone")
	}
}

func TestAChangeIsCheckedAppliedAndWrittenToItsScope(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, "prj-a"); err != nil {
		t.Fatal(err)
	}
	if err := store.Change("gap", "12", "project"); err != nil {
		t.Fatal(err)
	}
	if err := store.Change("dim", "true", "common"); err != nil {
		t.Fatal(err)
	}
	want := []saved{{"prj-a", map[string]any{"gap": 12.0}, nil}, {"", map[string]any{"dim": true}, nil}}
	if !reflect.DeepEqual(writes, want) {
		t.Fatalf("writes %+v, want %+v", writes, want)
	}
	if store.Status().Values["gap"] != 12.0 || store.Status().Values["dim"] != true {
		t.Fatalf("values %v", store.Status().Values)
	}
	if err := store.Reset([]string{"gap"}); err != nil {
		t.Fatal(err)
	}
	if last := writes[len(writes)-1]; last.project != "prj-a" || !reflect.DeepEqual(last.remove, []string{"gap"}) {
		t.Fatalf("the reset wrote %+v", last)
	}
}

// The order of the window sidebars takes the whole order, and the top and bottom sidebars have switches that are off at first
// (docs/spec/settings.md#values).
func TestTheOrderOfTheWindowSidebarsTakesTheWholeOrder(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if got := fmt.Sprint(store.Value("sidebarOrder"), store.Value("top"), store.Value("bottom")); got != "[left right top bottom] false false" {
		t.Fatalf("defaults: %s", got)
	}
	if err := store.Set(map[string]any{"sidebarOrder": []any{"top", "left", "right", "bottom"}, "top": true}, "common"); err != nil {
		t.Fatal(err)
	}
	if got := fmt.Sprint(store.Value("sidebarOrder"), store.Value("top")); got != "[top left right bottom] true" {
		t.Fatalf("changed: %s", got)
	}
}

func TestAValueOfAnotherFormIsRefusedWithItsReason(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes, workbench.SettingDefinition{Key: "acme.level", Plugin: "acme", Type: "integer", Minimum: 1, Maximum: 5, Default: 2.0})
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	cases := []struct {
		key   string
		value any
		want  string
	}{
		{"mode", "dusk", `Invalid setting mode: "dusk" is not one of "dark", "light", "system"`},
		{"dim", "yes", `Invalid setting dim: "yes" is not a boolean`},
		{"top", "yes", `Invalid setting top: "yes" is not a boolean`},
		{"sidebarOrder", []any{"left", "left", "top", "bottom"}, `Invalid setting sidebarOrder: ["left","left","top","bottom"] is not an order of "left", "right", "top", "bottom"`},
		{"sidebarOrder", []any{"left", "right", "top"}, `Invalid setting sidebarOrder: ["left","right","top"] is not an order of "left", "right", "top", "bottom"`},
		{"sidebarOrder", "left,right,top,bottom", `Invalid setting sidebarOrder: "left,right,top,bottom" is not an order of "left", "right", "top", "bottom"`},
		{"gap", 99.0, `Invalid setting gap: 99 is not an integer from 0 to 32`},
		{"memorySaverDelay", 1.0, `Invalid setting memorySaverDelay: 1`},
		// group.tint mixed the group colors of a theme into the fill of a group card, which the tokens of a card now give
		// (docs/spec/groups.md#drawing).
		{"group.tint", 50.0, `Unknown setting: group.tint`},
		{"acme.level", 9.0, `Invalid setting acme.level: integer value is outside its declared range`},
		{"nothing", 1.0, `Unknown setting: nothing`},
	}
	for _, c := range cases {
		err := store.Set(map[string]any{c.key: c.value}, "common")
		if err == nil || err.Error() != c.want {
			t.Errorf("%s = %v: %v, want %s", c.key, c.value, err, c.want)
		}
	}
	if len(writes) != 0 {
		t.Fatalf("a refused change was written: %+v", writes)
	}
	// A width outside its own slider range is refused; a relation to the other widths is not (docs/spec/settings.md#layout-values).
	err := store.Set(map[string]any{"sidebarWidth": 40.0 + 30}, "common")
	if err == nil || !strings.Contains(err.Error(), "Invalid setting sidebarWidth: 70 is not an integer from 80 to 800") {
		t.Fatalf("a width of 70 outside its slider range: %v", err)
	}
}

func TestAGlobalKeyHasNoProjectValueAndAProjectScopeNeedsAProject(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if err := store.Set(map[string]any{"gap": 2.0}, "project"); err == nil || err.Error() != "No project is selected" {
		t.Fatalf("no project: %v", err)
	}
	if err := store.Begin(nil, nil, "prj-a"); err != nil {
		t.Fatal(err)
	}
	if err := store.Set(map[string]any{"memorySaver": false}, "project"); err == nil || err.Error() != "memorySaver is global" {
		t.Fatalf("global: %v", err)
	}
	if err := store.Begin(nil, map[string]any{"textSize": 1.0}, "prj-a"); err == nil || !strings.Contains(err.Error(), "textSize is global") {
		t.Fatalf("a stored global override: %v", err)
	}
}

// The mode system is a declared choice, so a theme chosen in it stores the mode system and the scheme follows the appearance.
func TestChoosingAThemeInTheSystemModeStoresIt(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if err := store.Theme("paper", "system", "common"); err != nil {
		t.Fatalf("Theme in the mode system: %v", err)
	}
	if patch := writes[0].patch; patch["mode"] != "system" {
		t.Fatalf("patch %v; want mode system", patch)
	}
}

// The mode system is a declared choice, so a theme chosen in it stores the mode system and the scheme follows the appearance.
func TestChoosingAThemeInTheSystemModeStoresIt(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if err := store.Theme("paper", "system", "common"); err != nil {
		t.Fatalf("Theme in the mode system: %v", err)
	}
	if patch := writes[0].patch; patch["mode"] != "system" {
		t.Fatalf("patch %v; want mode system", patch)
	}
}

func TestChoosingAThemeSetsItsShape(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if err := store.Theme("paper", "", "common"); err != nil {
		t.Fatal(err)
	}
	patch := writes[0].patch
	if patch["theme"] != "paper" || patch["mode"] != "dark" {
		t.Fatalf("patch %v", patch)
	}
	for _, key := range []string{"gap", "radius", "font", "size"} {
		if _, ok := patch[key]; !ok {
			t.Fatalf("the theme leaves %s: %v", key, patch)
		}
	}
	if err := store.Theme("nothing", "", "common"); err == nil || err.Error() != "unknown theme: nothing" {
		t.Fatalf("unknown theme: %v", err)
	}
}

func TestTheDebugSwitchIsTheTraceAndEveryClassAtTrace(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	if store.DebugOn() {
		t.Fatal("the switch starts on")
	}
	if err := store.Debug(true); err != nil {
		t.Fatal(err)
	}
	if !store.DebugOn() {
		t.Fatalf("the switch stays off: %v", store.Status().Values)
	}
	if err := store.Debug(false); err != nil {
		t.Fatal(err)
	}
	if store.DebugOn() || store.Status().Values["diagnostics.performance"] != false {
		t.Fatalf("the switch stays on: %v", store.Status().Values)
	}
}

func TestTheStatusOfTheSettingsHasItsDeclaredMembers(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, map[string]any{"gap": 2.0}, "prj-a"); err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(store.Status())
	if err != nil {
		t.Fatal(err)
	}
	var status map[string]any
	if err := json.Unmarshal(text, &status); err != nil {
		t.Fatal(err)
	}
	if status["project"] != "prj-a" || !reflect.DeepEqual(status["overridden"], []any{"gap"}) || status["saving"] != false {
		t.Fatalf("status %v", status)
	}
}

func set(id string, sections ...string) workbench.StoredSet {
	return workbench.StoredSet{ID: id, Title: id, Sections: sections, Layout: "list"}
}

func TestANewSetTakesTheFirstFreeNumber(t *testing.T) {
	got := workbench.CreateSet([]workbench.StoredSet{set("set-1"), set("set-3")})
	last := got[len(got)-1]
	if last.ID != "set-2" || last.Title != "새 세트" || last.Layout != "list" || len(last.Sections) != 0 {
		t.Fatalf("new set %+v", last)
	}
}

func TestASetChangesItsTitleAndItsLayoutWithinTheirForms(t *testing.T) {
	sets := []workbench.StoredSet{set("a")}
	title, layout := "이름", "tabs"
	got, err := workbench.UpdateSet(sets, "a", &title, &layout)
	if err != nil || got[0].Title != "이름" || got[0].Layout != "tabs" || sets[0].Title != "a" {
		t.Fatalf("%+v %v, the input %+v", got, err, sets)
	}
	empty := ""
	if _, err := workbench.UpdateSet(sets, "a", &empty, nil); err == nil || err.Error() != "set title must be 1 to 40 characters" {
		t.Fatalf("empty title: %v", err)
	}
	wrong := "grid"
	if _, err := workbench.UpdateSet(sets, "a", nil, &wrong); err == nil || err.Error() != "set layout must be list or tabs" {
		t.Fatalf("wrong layout: %v", err)
	}
	if _, err := workbench.UpdateSet(sets, "b", &title, nil); err == nil || err.Error() != "unknown set b" {
		t.Fatalf("unknown set: %v", err)
	}
}

func TestTheRowsOfASetAddAndRemove(t *testing.T) {
	registered := []string{"p", "q", "r"}
	sets := []workbench.StoredSet{set("a", "p", "q")}
	row := func(sets []workbench.StoredSet, action string, index int, section string) ([]workbench.StoredSet, error) {
		return workbench.ChangeRow(sets, "a", action, index, section, registered)
	}
	got, err := row(sets, "add", 0, "r")
	if err != nil || !reflect.DeepEqual(got[0].Sections, []string{"p", "q", "r"}) {
		t.Fatalf("add %+v %v", got, err)
	}
	if _, err := row(sets, "add", 0, "p"); err == nil || err.Error() != "section p is already in set a" {
		t.Fatalf("a repeated section: %v", err)
	}
	if _, err := row(sets, "add", 0, "x"); err == nil || err.Error() != "unknown section x" {
		t.Fatalf("unknown section: %v", err)
	}
	if _, err := row(sets, "add", 0, ""); err == nil || err.Error() != "unknown section " {
		t.Fatalf("an add without a section: %v", err)
	}
	got, err = row(sets, "remove", 0, "")
	if err != nil || !reflect.DeepEqual(got[0].Sections, []string{"q"}) {
		t.Fatalf("remove %+v %v", got, err)
	}
	got, err = row(sets, "remove", 1, "")
	if err != nil || !reflect.DeepEqual(got[0].Sections, []string{"p"}) {
		t.Fatalf("remove the last row %+v %v", got, err)
	}
	if _, err := row(sets, "remove", 2, ""); err == nil || err.Error() != "set a has no row 2" {
		t.Fatalf("remove a missing row: %v", err)
	}
	// The spec has no reorder and no choose row action (docs/spec/settings.md#pages): a section moves by removing and adding it.
	for _, action := range []string{"choose", "up", "down"} {
		if _, err := row(sets, action, 0, "r"); err == nil || err.Error() != "unknown row action "+action {
			t.Fatalf("%s: %v", action, err)
		}
	}
	if _, err := row(got, "add", 0, "p"); err == nil || err.Error() != "section p is already in set a" {
		t.Fatalf("add after a removal of the same section: %v", err)
	}
	full := []workbench.StoredSet{set("a", "p", "q", "r")}
	if _, err := workbench.ChangeRow(full, "a", "add", 0, "p", registered); err == nil || err.Error() != "section p is already in set a" {
		t.Fatalf("add to a full set: %v", err)
	}
	if !reflect.DeepEqual(sets[0].Sections, []string{"p", "q"}) {
		t.Fatalf("the input changed: %+v", sets)
	}
}

func TestAChoiceOfASidebarReplacesItsLinkAndOffRemovesIt(t *testing.T) {
	links, err := workbench.ChooseLink(nil, "left", "", "a")
	if err != nil || !reflect.DeepEqual(links, []workbench.StoredLink{{Place: "left", Set: "a"}}) {
		t.Fatalf("%+v %v", links, err)
	}
	links, err = workbench.ChooseLink(links, "left", "", "b")
	if err != nil || len(links) != 1 || links[0].Set != "b" {
		t.Fatalf("%+v %v", links, err)
	}
	links, err = workbench.ChooseLink(links, "left", "", "off")
	if err != nil || len(links) != 0 {
		t.Fatalf("%+v %v", links, err)
	}
	if _, err := workbench.ChooseLink(nil, "left", "acme", "a"); err == nil || err.Error() != "invalid plugin for left" {
		t.Fatalf("a plugin of a general choice: %v", err)
	}
	if _, err := workbench.ChooseLink(nil, "window-left", "", "a"); err == nil || err.Error() != "invalid plugin for window-left" {
		t.Fatalf("no plugin of a window choice: %v", err)
	}
	if _, err := workbench.ChooseLink(nil, "left", "", "inherit"); err == nil || err.Error() != "left has no inherit choice" {
		t.Fatalf("inherit: %v", err)
	}
	// Every side of the window takes a general choice and a plugin window choice (docs/spec/external-sidebars.md).
	for _, side := range []string{"top", "bottom"} {
		if links, err := workbench.ChooseLink(nil, side, "", "a"); err != nil || len(links) != 1 || links[0].Place != side {
			t.Fatalf("the general choice of %s: %+v %v", side, links, err)
		}
		if links, err := workbench.ChooseLink(nil, "window-"+side, "acme", "a"); err != nil || len(links) != 1 || links[0].Place != "window-"+side {
			t.Fatalf("the window choice of %s: %+v %v", side, links, err)
		}
		if _, err := workbench.ChooseLink(nil, side, "acme", "a"); err == nil || err.Error() != "invalid plugin for "+side {
			t.Fatalf("a plugin of the general choice of %s: %v", side, err)
		}
	}
}

func TestDeletingASetRemovesTheLinksToIt(t *testing.T) {
	sets, links, err := workbench.DeleteSet([]workbench.StoredSet{set("a"), set("b")},
		[]workbench.StoredLink{{Place: "left", Set: "a"}, {Place: "right", Set: "b"}}, "a")
	if err != nil || len(sets) != 1 || sets[0].ID != "b" || len(links) != 1 || links[0].Set != "b" {
		t.Fatalf("%+v %+v %v", sets, links, err)
	}
	if _, _, err := workbench.DeleteSet(nil, nil, "a"); err == nil || err.Error() != "unknown set a" {
		t.Fatalf("unknown set: %v", err)
	}
}

func TestAStoredSettingOfALoadedPluginMustBeDeclared(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(map[string]any{"acme.gone": 1.0}, nil, ""); err != nil {
		t.Fatalf("the setting of a plugin that is not loaded stays in the file: %v", err)
	}
	store.Loaded(workbench.LoadedPlugin{ID: "acme"})
	err := store.Begin(map[string]any{"acme.gone": 1.0}, nil, "")
	if err == nil || !strings.Contains(err.Error(), "unknown setting acme.gone") {
		t.Fatalf("the error is %v", err)
	}
}

// cardSplit is a key of an earlier setting: every split adds the card as an insert of the layout does (docs/spec/settings.md#earlier-formats), so a
// settings file that holds it is refused.
func TestAStoredCardSplitIsAnUnknownSetting(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	err := store.Begin(map[string]any{"cardSplit": "even"}, nil, "")
	if err == nil || err.Error() != "settings.json: unknown setting cardSplit" {
		t.Fatalf("the error is %v", err)
	}
}

// The application is written in the languages of its menu, its default language first, so the language it shows follows the system.
func TestTheApplicationIsWrittenInTheLanguagesOfItsMenu(t *testing.T) {
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	languages := catalog.AppLanguages()
	if len(languages) != len(catalog.MenuLanguages) || languages[0] != catalog.Default {
		t.Fatalf("the languages are %v of the menu languages %v with the default %s", languages, catalog.MenuLanguages, catalog.Default)
	}
	for _, language := range catalog.MenuLanguages {
		if !slices.Contains(languages, language.ID) {
			t.Fatalf("the languages %v lack %s", languages, language.ID)
		}
	}
}

// core.settings reports the common value of every setting apart from its effective value: a setting that the selected project
// overrides has its project value in values and its common value in common, the default when the common settings store none
// (docs/spec/settings.md#status).
func TestTheStatusReportsTheCommonValueOfEverySetting(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(map[string]any{"gap": 8.0}, map[string]any{"gap": 12.0}, "prj-a"); err != nil {
		t.Fatal(err)
	}
	status := store.Status()
	if status.Values["gap"] != 12.0 || status.Common["gap"] != 8.0 {
		t.Fatalf("the gap is %v in values and %v in common", status.Values["gap"], status.Common["gap"])
	}
	if status.Common["mode"] != store.Defaults()["mode"] {
		t.Fatalf("the common mode is %v, not the default %v", status.Common["mode"], store.Defaults()["mode"])
	}
	if !slices.Equal(slices.Sorted(maps.Keys(status.Common)), slices.Sorted(maps.Keys(status.Values))) {
		t.Fatalf("common holds %v and values %v", slices.Sorted(maps.Keys(status.Common)), slices.Sorted(maps.Keys(status.Values)))
	}
}

// The sets and links of the settings are checked as validateSidebars and checkSidebarReferences of @soksak/plugin-api check them, with
// the same messages: a change that breaks a rule writes nothing, and a reference to a plugin that is not loaded is kept
// (docs/spec/settings.md#stored-sets-and-links).
func TestTheSetsAndLinksAreCheckedAsThePageChecksThem(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	store.Loaded(workbench.LoadedPlugin{ID: "acme", Surface: true, Sections: []workbench.LoadedSection{{ID: "acme.tree"}}})
	store.Loaded(workbench.LoadedPlugin{ID: "solo"})
	if err := store.Begin(nil, nil, ""); err != nil {
		t.Fatal(err)
	}
	const good = `{"id":"a","title":"a","sections":["acme.tree"],"layout":"list"}`
	places := "settings: every link requires a place (left, right, top, bottom, window-left, window-right, window-top, window-bottom, card-left, card-right, card-top, card-bottom) and a known set"
	cases := []struct{ sets, links, want string }{
		{`{}`, `[]`, "settings: sidebars requires sets and links"},
		{`[{"id":"a","sections":[],"layout":"list"}]`, `[]`, "settings: every set requires id, title, and sections"},
		{`[{"id":"","title":"a","sections":[],"layout":"list"}]`, `[]`, "settings: every set requires id, title, and sections"},
		{`[{"id":"a","title":"a","sections":[],"layout":"list","color":"red"}]`, `[]`, "settings set a: unknown field color"},
		{`[{"id":"a","title":"","sections":[],"layout":"list"}]`, `[]`, "settings: set a title must be 1 to 40 characters"},
		{`[{"id":"a","title":"` + strings.Repeat("가", 41) + `","sections":[],"layout":"list"}]`, `[]`, "settings: set a title must be 1 to 40 characters"},
		{`[{"id":"a","title":"a","sections":[""],"layout":"list"}]`, `[]`, "settings: set a sections must be section ids"},
		{`[{"id":"a","title":"a","sections":["acme.tree","acme.tree"],"layout":"list"}]`, `[]`, "settings: set a lists section acme.tree twice"},
		{`[{"id":"a","title":"a","sections":[],"layout":"grid"}]`, `[]`, "settings: set a layout must be list or tabs"},
		{`[{"id":"off","title":"a","sections":[],"layout":"list"}]`, `[]`, "settings: set id off is reserved"},
		{`[` + good + `,` + good + `]`, `[]`, "settings: duplicate set a"},
		{`[` + good + `]`, `[{"place":"middle","plugin":null,"set":"a"}]`, places},
		{`[` + good + `]`, `[{"place":"left","plugin":null,"set":"a","x":1}]`, "settings link: unknown field x"},
		{`[` + good + `]`, `[{"place":"card-left","plugin":"","set":"a"}]`, "settings: a link plugin is null or a plugin id"},
		{`[` + good + `]`, `[{"place":"left","plugin":"acme","set":"a"}]`, "settings: a general window link requires plugin null"},
		{`[` + good + `]`, `[{"place":"card-left","plugin":null,"set":"a"}]`, "settings: a card-left link names a plugin"},
		{`[` + good + `]`, `[{"place":"card-left","plugin":"acme","set":"b"}]`, "settings: a card-left link requires a known set: b"},
		{`[` + good + `]`, `[{"place":"left","plugin":null,"set":"a"},{"place":"left","plugin":null,"set":"a"}]`, "settings: link left general appears twice"},
		{`[{"id":"a","title":"a","sections":["acme.gone"],"layout":"list"}]`, `[]`, "settings: set a names unknown section acme.gone"},
		{`[` + good + `]`, `[{"place":"card-left","plugin":"solo","set":"a"}]`, "settings: link names plugin solo without a surface"},
	}
	parse := func(text string) any {
		var value any
		if err := json.Unmarshal([]byte(text), &value); err != nil {
			t.Fatal(err)
		}
		return value
	}
	for _, c := range cases {
		err := store.Set(map[string]any{"sets": parse(c.sets), "links": parse(c.links)}, "common")
		if err == nil || err.Error() != c.want {
			t.Errorf("sets %s links %s: %v, want %s", c.sets, c.links, err, c.want)
		}
	}
	if len(writes) != 0 {
		t.Fatalf("a refused change was written: %+v", writes)
	}
	// A link of a plugin that is not loaded keeps a set that only that plugin declared, and a set keeps a section of such a plugin.
	kept := map[string]any{"sets": parse(`[{"id":"a","title":"a","sections":["acme.tree","other.view"],"layout":"tabs"}]`),
		"links": parse(`[{"place":"card-left","plugin":"other","set":"other.side"},{"place":"left","plugin":null,"set":"a"}]`)}
	if err := store.Set(kept, "common"); err != nil {
		t.Fatalf("the references to a plugin that is not loaded are refused: %v", err)
	}
}

// A window takes the sets and links that the settings accepted, also a link of a plugin that is not loaded to a set that only that
// plugin declared, and its sidebars keep showing.
func TestAWindowTakesALinkThatTheSettingsKeep(t *testing.T) {
	f := sidebarShell(t)
	links := []any{map[string]any{"place": "left", "plugin": nil, "set": "set-install"},
		map[string]any{"place": "window-right", "plugin": "boxprobe", "set": "set-boxprobe"},
		map[string]any{"place": "card-left", "plugin": "other", "set": "other.side"}}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"links": links}})
	if name := element(t, f.tester, "core.sidebar.section.name", "left/fieldprobe.tree"); name.Label != "파일 트리" {
		t.Fatalf("the left sidebar shows %q", name.Label)
	}
}

// The project home shows the common settings: leaving a project for the home selects no project, and selecting the project in the home
// selects it again with its overrides, as browse and open of packages/workbench/projects.js select the project of the settings.
func TestTheHomeShowsTheCommonSettings(t *testing.T) {
	f := viewShell(t)
	type settings struct {
		Values     map[string]any `json:"values"`
		Project    *string        `json:"project"`
		Overridden []string       `json:"overridden"`
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "dark"}, "scope": "common"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "light"}, "scope": "project"})
	// The store tells the window of the write, and the record of the project takes the stored overrides.
	f.shell.Event("workspace-changed", nil)
	f.settle()
	if shown := status[settings](t, f, "core.settings"); shown.Values["mode"] != "light" || shown.Project == nil {
		t.Fatalf("the project shows %+v", shown)
	}
	f.run("core.projects.browse", nil)
	if shown := status[settings](t, f, "core.settings"); shown.Values["mode"] != "dark" || shown.Project != nil || len(shown.Overridden) != 0 {
		t.Fatalf("the home shows %+v, not the common settings", shown)
	}
	// The home selects the first row, which is the one project of the window.
	f.run("core.home.open", map[string]string{})
	if shown := status[settings](t, f, "core.settings"); shown.Values["mode"] != "light" || shown.Project == nil || !slices.Equal(shown.Overridden, []string{"mode"}) {
		t.Fatalf("the project shows %+v after the selection", shown)
	}
}

// A project that the window opens again from the home shows the overrides that the store holds, also before the change event of
// the write of its overrides arrived, as selectProject of packages/workbench/settings.js reads the store.
func TestAProjectOpenedFromTheHomeShowsItsOverrides(t *testing.T) {
	f := viewShell(t)
	type settings struct {
		Values  map[string]any `json:"values"`
		Project *string        `json:"project"`
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "dark"}, "scope": "common"})
	// The change event of the store write has not arrived yet, so the record of the project still holds no override; the store holds it.
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "light"}, "scope": "project"})
	f.settle()
	shown := status[settings](t, f, "core.settings")
	if shown.Project == nil || shown.Values["mode"] != "light" {
		t.Fatalf("the project shows %+v", shown)
	}
	project := *shown.Project
	f.run("core.projects.browse", nil)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "light"}})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "dark"}})
	f.settle()
	f.run("core.project.activate", map[string]string{"id": project})
	f.settle()
	if shown := status[settings](t, f, "core.settings"); shown.Values["mode"] != "light" || shown.Project == nil {
		t.Fatalf("the project opened from the home shows %+v, not its override", shown)
	}
}

// core.project.activate answers when the project is shown, so a reader of the settings after the answer reads the settings of the
// project, as activate of packages/workbench/projects.js resolves after showProject.
func TestTheActivationAnswersWhenTheProjectIsShown(t *testing.T) {
	f := viewShell(t)
	type settings struct {
		Values  map[string]any `json:"values"`
		Project *string        `json:"project"`
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "dark"}, "scope": "common"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"mode": "light"}, "scope": "project"})
	f.settle()
	project := *status[settings](t, f, "core.settings").Project
	f.run("core.projects.browse", nil)
	f.settle()
	answered := false
	f.shell.Registry().RunLater("core.project.activate", json.RawMessage(`{"id":"`+project+`"}`), func(_ any, err error) {
		if err != nil {
			t.Errorf("the activation failed: %v", err)
		}
		answered = true
		if shown := status[settings](t, f, "core.settings"); shown.Values["mode"] != "light" || shown.Project == nil {
			t.Errorf("the settings at the answer of the activation are %+v, not those of the project", shown)
		}
	})
	f.settle()
	if !answered {
		t.Fatal("the activation did not answer")
	}
}

// core.settings declares overridden as an array in exposure.json, including
// an empty array before overrides exist and after the last reset.
func TestCoreSettingsOverriddenIsAnArrayAcrossEmptyAndReset(t *testing.T) {
	f := viewShell(t)
	read := func() []any {
		t.Helper()
		observed := status[map[string]any](t, f, "core.settings")
		keys, ok := observed["overridden"].([]any)
		if !ok {
			t.Fatalf("public core.settings.overridden must be an array, got %#v in %+v", observed["overridden"], observed)
		}
		return keys
	}
	initial := status[struct {
		Overridden []string `json:"overridden"`
	}](t, f, "core.settings")
	for _, key := range initial.Overridden {
		f.run("core.settings.reset", map[string]any{"keys": []string{key}, "scope": "project"})
	}
	if keys := read(); len(keys) != 0 {
		t.Fatalf("reset settings retained overrides: %v", keys)
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"gap": 10.0}, "scope": "project"})
	if keys := read(); !reflect.DeepEqual(keys, []any{"gap"}) {
		t.Fatalf("the actual project override is %v", keys)
	}
	f.run("core.settings.reset", map[string]any{"keys": []string{"gap"}, "scope": "project"})
	if keys := read(); len(keys) != 0 {
		t.Fatalf("last reset retained overrides: %v", keys)
	}
}

func TestErrorToastDismissalSecondsRequireAWholeCommonValue(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(nil, nil, "prj-a"); err != nil {
		t.Fatal(err)
	}
	const key = "problemToastDismissSeconds"
	for _, value := range []any{0.0, -1.0, 1.25, 2147484.0, "5"} {
		if err := store.Set(map[string]any{key: value}, "common"); err == nil {
			t.Errorf("the store accepted %v (%T)", value, value)
		}
	}
	if err := store.Set(map[string]any{key: 5.0}, "project"); err == nil {
		t.Error("the store accepted a project-specific dismissal delay")
	}
	if len(writes) != 0 {
		t.Fatalf("refused values were written: %+v", writes)
	}
	if err := store.Change(key, "7", "common"); err != nil {
		t.Fatalf("a numeric field value was refused: %v", err)
	}
	if len(writes) != 1 || writes[0].project != "" || writes[0].patch[key] != 7.0 {
		t.Fatalf("the numeric field wrote %+v", writes)
	}
}

// A refused change puts back the values that the change replaced, and removes the override that the change added.
func TestARefusedChangeRestoresTheValuesItReplaced(t *testing.T) {
	var restores []func()
	store, err := workbench.NewSettingsStore(embeddedCatalog(t), nil, func(_ string, _ map[string]any, _ []string, restore func()) {
		restores = append(restores, restore)
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := store.Begin(map[string]any{"mode": "light"}, nil, "prj-a"); err != nil {
		t.Fatal(err)
	}
	mode, gap := store.Value("mode"), store.Value("gap")
	if err := store.Set(map[string]any{"mode": "dark"}, "common"); err != nil {
		t.Fatal(err)
	}
	if err := store.Set(map[string]any{"gap": 20.0}, "project"); err != nil {
		t.Fatal(err)
	}
	if store.Value("mode") != "dark" || store.Value("gap") != 20.0 || !store.Overridden("gap") {
		t.Fatalf("the changes did not apply: mode %v, gap %v", store.Value("mode"), store.Value("gap"))
	}
	restores[1]()
	if store.Overridden("gap") || store.Value("gap") != gap {
		t.Fatalf("the refused project change left gap %v, overridden %v, not %v", store.Value("gap"), store.Overridden("gap"), gap)
	}
	restores[0]()
	if store.Value("mode") != mode {
		t.Fatalf("the refused common change left mode %v, not %v", store.Value("mode"), mode)
	}
}

// A refused change leaves a key that a later pending change has set to that later value.
func TestARefusedChangeKeepsTheValueOfALaterPendingChange(t *testing.T) {
	var restores []func()
	store, err := workbench.NewSettingsStore(embeddedCatalog(t), nil, func(_ string, _ map[string]any, _ []string, restore func()) {
		restores = append(restores, restore)
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := store.Begin(map[string]any{"gap": 8.0}, nil, "prj-a"); err != nil {
		t.Fatal(err)
	}
	if err := store.Set(map[string]any{"gap": 10.0}, "common"); err != nil {
		t.Fatal(err)
	}
	if err := store.Set(map[string]any{"gap": 14.0}, "common"); err != nil {
		t.Fatal(err)
	}
	restores[0]()
	if store.Value("gap") != 14.0 {
		t.Fatalf("the refused earlier change replaced the later pending value: gap %v, not 14", store.Value("gap"))
	}
	restores[1]()
	if store.Value("gap") != 10.0 {
		t.Fatalf("the refused later change left gap %v, not 10", store.Value("gap"))
	}
}

// A stored first width outside the min–max range loads and is drawn as stored; a change refuses only the change that leaves the order false, and a
// change that brings the width back into the range succeeds (docs/spec/settings.md#layout-values).
func TestAStoredWidthOutsideTheRangeLoadsAndTheFixChangeSucceeds(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	stored := map[string]any{"sidebarMinWidth": float64(300), "sidebarMaxWidth": float64(500), "sidebarWidth": float64(200)}
	if err := store.Begin(stored, nil, ""); err != nil {
		t.Fatalf("the stored width outside the range is refused at load: %v", err)
	}
	if err := store.Change("sidebarWidth", float64(300), "common"); err != nil {
		t.Fatalf("the change that brings the width into the range is refused: %v", err)
	}
}

// The label of a plugin category is its value in categoryLabels of workbench.json, and a category without a value shows its name
// (docs/spec/settings.md#plugins).
func TestTheCategoryLabelIsDeclaredAndUnlabelledCategoriesShowTheirName(t *testing.T) {
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	if got := catalog.CategoryLabel("terminal"); got != "터미널" {
		t.Fatalf("the label of the category terminal is %q, want 터미널", got)
	}
	if got := catalog.CategoryLabel("unlabelled-category"); got != "unlabelled-category" {
		t.Fatalf("the label of an unlabelled category is %q, want its name", got)
	}
}
