package workbench

import (
	"encoding/json"
	"strings"
	"testing"
)

// A page declaration lowers to its sections in declaration order, and each item to the exposed element of its component, so the three
// items of two sections draw as three exposed controls in order (docs/spec/settings.md#declaration).
func TestADeclaredPageLowersSectionsAndItemsInOrder(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{
			{Component: "Toggle", Label: "Dim", Key: "dim"},
		}},
		{ID: "two", Label: "Second", Items: []DeclaredItem{
			{Component: "Segmented", Label: "Mode", Key: "mode"},
			{Component: "Select", Label: "Opening", Key: "projectOpening"},
		}},
	}}
	plan, err := planDeclaredPage(page)
	if err != nil {
		t.Fatalf("a valid page is refused: %v", err)
	}
	var labels, names, keys []string
	for _, section := range plan {
		labels = append(labels, section.label)
		for _, item := range section.items {
			names = append(names, item.exposure)
			keys = append(keys, item.key)
		}
	}
	if strings.Join(labels, ",") != "First,Second" {
		t.Fatalf("section labels = %v; want First, Second", labels)
	}
	if strings.Join(names, ",") != "core.settings-tab.set,core.settings-tab.choice,core.settings-tab.choice" {
		t.Fatalf("exposed controls = %v", names)
	}
	if strings.Join(keys, ",") != "dim,mode,projectOpening" {
		t.Fatalf("item keys = %v; want dim, mode, projectOpening", keys)
	}
}

// A component that is not in the component set refuses the page, and the error names the component.
func TestADeclaredPageRefusesAnUnknownComponentByName(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{{Component: "Dropdown", Label: "X", Key: "x"}}},
	}}
	_, err := planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Dropdown") {
		t.Fatalf("an unknown component error = %v; want it to name Dropdown", err)
	}
}

// A Search lowers to the search field exposure with its command, placeholder and shortcut name, and a Search without a command is
// refused with an error that names the component (docs/spec/settings.md#controls).
func TestADeclaredSearchLowersToItsFieldWithItsCommandAndShortcut(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{
			{Component: "Search", Label: "Find", Command: "core.settings-tab.find", Placeholder: "설정 찾기", Shortcut: "core.settings-tab.find.focus"},
		}},
	}}
	plan, err := planDeclaredPage(page)
	if err != nil {
		t.Fatalf("a valid Search is refused: %v", err)
	}
	item := plan[0].items[0]
	if item.exposure != "core.settings-tab.find" || item.command != "core.settings-tab.find" || item.placeholder != "설정 찾기" || item.shortcut != "core.settings-tab.find.focus" {
		t.Fatalf("the Search lowered to %+v", item)
	}
	page.Sections[0].Items[0].Command = ""
	_, err = planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Search") || !strings.Contains(err.Error(), "command") {
		t.Fatalf("a Search without a command error = %v; want it to name Search and command", err)
	}
}

// A Search field on a component that takes none of them is refused by name, so no value of a declaration is dropped.
func TestADeclaredPageRefusesASearchFieldOnAnotherComponent(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{{Component: "Toggle", Label: "Dim", Key: "dim", Shortcut: "x"}}},
	}}
	_, err := planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Toggle") {
		t.Fatalf("a Toggle with a shortcut error = %v; want it to name Toggle", err)
	}
}

// A plugin page declares its six setting components, and each one lowers to its exposed element, so the renderer draws the page from
// its plan (docs/spec/settings.md#controls).
func TestADeclaredPageLowersTheSixSettingComponents(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "One", Items: []DeclaredItem{
			{Component: "Toggle", Label: "T", Key: "t"},
			{Component: "Segmented", Label: "G", Key: "g"},
			{Component: "Select", Label: "S", Key: "s"},
			{Component: "Number", Label: "N", Key: "n"},
			{Component: "Slider", Label: "L", Key: "l"},
			{Component: "Text", Label: "X", Key: "x"},
		}},
	}}
	plan, err := planDeclaredPage(page)
	if err != nil {
		t.Fatalf("a page with the six setting components is refused: %v", err)
	}
	want := []string{"core.settings-tab.set", "core.settings-tab.choice", "core.settings-tab.choice", "core.settings-tab.step",
		"core.settings-tab.step", "core.settings-tab.text"}
	for i, item := range plan[0].items {
		if item.exposure != want[i] {
			t.Fatalf("item %d (%s) lowered to %q; want %q", i, item.label, item.exposure, want[i])
		}
	}
}

// A key that two items of one plugin declare is refused by name at load, because the first item would otherwise win silently.
func TestADeclaredPluginKeyDeclaredTwiceIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"demo","version":"0.0.1","manifest":{"name":"Demo","description":"Demo.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false},{"component":"Toggle","label":"B","key":"flag","default":true}]}]}]}}]}`)
	_, _, err := readLoadedPlugins(installed, []byte(`{"settings":{}}`))
	want := "plugin demo: setting flag is declared twice"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Fatalf("readLoadedPlugins error = %v; want it to contain %q", err, want)
	}
}

// An environment value for a key that the plugin does not declare is refused by name at load, and no value is dropped silently.
func TestAEnvironmentSettingNotDeclaredIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"demo","version":"0.0.1","manifest":{"name":"Demo","description":"Demo.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false}]}]}]}}]}`)
	_, _, err := readLoadedPlugins(installed, []byte(`{"settings":{"demo":{"ghost":1}}}`))
	want := "plugin demo: environment setting ghost is not declared by the plugin"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Fatalf("readLoadedPlugins error = %v; want it to contain %q", err, want)
	}
}

// A plugin whose settings page names a component that mygo does not draw yet is refused alone, by name, and the other plugins of the
// document remain (docs/spec/settings.md#declarations).
func TestAPluginPageWithAComponentMygoDoesNotDrawIsRefusedAlone(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false},{"component":"Badge","label":"B","source":"decl.state"}]}]}]}},` +
		`{"id":"ok","version":"0.0.1","manifest":{"name":"Ok","description":"Ok.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	var document struct {
		Plugins []struct {
			ID string `json:"id"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal(kept, &document); err != nil {
		t.Fatal(err)
	}
	if len(document.Plugins) != 1 || document.Plugins[0].ID != "ok" {
		t.Fatalf("the plugins that remain are %+v; want only ok", document.Plugins)
	}
	want := "settings: plugin decl page main item 1: component Badge is not drawn on mygo"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// A Search item of a plugin page is planned with its command and placeholder and no setting, and its draft key is the plugin, the page and
// the position of the item (docs/spec/settings.md#declarations).
func TestAPluginSearchItemIsPlannedWithItsCommandAndDraftKey(t *testing.T) {
	pages := []DeclaredPage{{ID: "main", Label: "Main", Sections: []DeclaredSection{{ID: "one", Label: "One", Items: []DeclaredItem{
		{Component: "Toggle", Label: "A", Key: "flag", Default: false},
		{Component: "Search", Label: "Find", Command: "decl.find", Placeholder: "설정 찾기"},
	}}}}}
	plans, definitions, err := planPluginPages("decl", pages)
	if err != nil {
		t.Fatalf("a page with a Search item is refused: %v", err)
	}
	if len(definitions) != 1 {
		t.Fatalf("the settings of the page are %d; want the Toggle alone", len(definitions))
	}
	search := plans[0][0].items[1]
	if search.command != "decl.find" || search.placeholder != "설정 찾기" || search.draft != "decl/main/1" {
		t.Fatalf("the Search item is planned as command %q, placeholder %q, draft %q; want decl.find, 설정 찾기, decl/main/1",
			search.command, search.placeholder, search.draft)
	}
}

// A plugin page with a Search item is not refused for a component that mygo does not draw yet.
func TestAPluginPageWithASearchItemIsNotRefused(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Search","label":"Find","command":"decl.find","placeholder":"설정 찾기"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil || len(refused) != 0 || len(kept) == 0 || !strings.Contains(string(kept), `"decl"`) {
		t.Fatalf("dropUndrawn refused the Search page: kept %s, refused %v, error %v", kept, refused, err)
	}
}
