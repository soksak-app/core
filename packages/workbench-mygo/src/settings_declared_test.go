package workbench

import (
	"encoding/json"
	"strings"
	"testing"
)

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

// A plugin whose settings page names a core-status component (PluginRow) is refused alone, by name, and the other plugins of the
// document remain (docs/spec/settings.md#declarations).
func TestAPluginPageWithAPluginRowIsRefusedAlone(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false},{"component":"PluginRow","label":"B","source":"decl.rows"}]}]}]}},` +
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
	want := "settings: plugin decl page main item 1: component PluginRow reads a core status and is not allowed on a plugin page"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// A plugin whose settings page names SetList is refused alone, by name: SetList reads the core statuses of the sets, which a plugin item
// cannot declare (docs/spec/settings.md#declarations). The criterion of F1371 changes to this refusal under F1380.
func TestAPluginPageWithASetListIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"SetList","label":"B","source":"decl.sets","commands":["decl.create"]}]}]}]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component SetList reads a core status and is not allowed on a plugin page"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// A plugin whose settings page names AccountList is kept and its page is drawn, because the reader of plugin.json accepts it on a plugin
// page and the settings tab of mygo draws it (docs/spec/settings.md#declarations).
func TestAPluginPageWithAnAccountListIsKept(t *testing.T) {
	item := `{"component":"AccountList","label":"B","source":"decl.accounts","commands":["decl.a","decl.b","decl.c","decl.d","decl.e","decl.f"]}`
	page := `{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` + item + `]}]}`
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` + page + `]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	if len(refused) != 0 {
		t.Fatalf("refusals are %v; want none", refused)
	}
	if !strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("the plugins that remain are %s; want decl", kept)
	}
	_, shell := browseShell(t, 1, func(map[string]any) {})
	shell.setupOperations = NewSetupOperations(nil, func() {}, func(error) {})
	var declared DeclaredPage
	if err := json.Unmarshal([]byte(page), &declared); err != nil {
		t.Fatal(err)
	}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := shell.declaredPage(b, declared, "decl"); err != nil {
		t.Errorf("the plugin page is refused: %v", err)
	}
}

// A plugin whose settings page names a component whose source is a core status is refused alone, by name: a plugin item reads only the
// statuses that its plugin declares (docs/spec/settings.md#declarations). The change replaces the earlier kept case of these components.
func TestAPluginPageWithACoreStatusComponentIsRefusedByName(t *testing.T) {
	items := map[string]string{
		"LookPreview":   `{"component":"LookPreview","label":"B","source":"core.settings"}`,
		"SetList":       `{"component":"SetList","label":"B","source":"core.settings","commands":["core.settings.sets.create","core.settings.sets.delete","core.settings.link","core.settings.sets.update","core.settings.sets.row"]}`,
		"SetupStatus":   `{"component":"SetupStatus","label":"B","source":"core.setup","commands":["core.setup.check","core.setup.install","core.setup.change"]}`,
		"PluginHead":    `{"component":"PluginHead","label":"B","source":"core.plugins","commands":["core.settings-tab.search","core.settings-tab.filter","core.plugins.update-all","core.app.release","core.app.update","core.plugins.replace"]}`,
		"InstalledList": `{"component":"InstalledList","label":"B","source":"core.plugins","commands":["core.plugins.install","core.plugins.update","core.plugins.enable","core.plugins.disable","core.settings-tab.plugin","core.settings-tab.nav"]}`,
		"BrowseHead":    `{"component":"BrowseHead","label":"B","source":"core.plugins","commands":["core.settings-tab.browse"]}`,
		"BrowseRow":     `{"component":"BrowseRow","label":"B","source":"core.plugins","commands":["core.plugins.install","core.settings-tab.plugin","core.settings-tab.browse"]}`,
		"PluginRow":     `{"component":"PluginRow","label":"B","source":"core.plugins","commands":["core.plugins.update","core.plugins.enable","core.plugins.disable","core.settings-tab.plugin"]}`,
	}
	for _, component := range []string{"LookPreview", "SetList", "SetupStatus", "PluginHead", "InstalledList", "BrowseHead", "BrowseRow", "PluginRow"} {
		page := `{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` + items[component] + `]}]}`
		installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` + page + `]}}]}`)
		_, refused, err := dropUndrawn(installed)
		if err != nil {
			t.Fatalf("%s: dropUndrawn returned %v", component, err)
		}
		want := "settings: plugin decl page main item 0: component " + component + " reads a core status and is not allowed on a plugin page"
		if len(refused) != 1 || refused[0].Error() != want {
			t.Errorf("%s: refusals are %v; want exactly %q", component, refused, want)
		}
	}
}

// A plugin whose settings page names a component that is not in the component set is refused alone, by name.
func TestAPluginPageWithAnUnknownComponentIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Dial","label":"D","key":"dial"}]}]}]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component Dial is not in the component set"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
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

// A Button of the sheet (primary, sm or disabled) is drawn as the settings tab draws a button, so a plugin page with one stays
// loaded (docs/spec/settings.md#controls).
func TestADeclaredPageWithAButtonOfTheSheetStaysLoaded(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Button","label":"Run","command":"decl.run","variant":"primary"},` +
		`{"component":"Button","label":"Small","command":"decl.small","size":"sm"},` +
		`{"component":"Button","label":"Off","command":"decl.off","disabled":true}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	if len(refused) != 0 || !strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("a page with buttons of the sheet is refused: %v", refused)
	}
}

// A Button of the variant danger is drawn by the Button of the set, and a variant that the set does not have is refused by name.
func TestADeclaredPageRefusesAButtonVariantTheSetDoesNotHave(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Button","label":"Remove","command":"decl.remove","variant":"danger"},` +
		`{"component":"Button","label":"Other","command":"decl.other","variant":"outline"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 1: variant outline is not a variant of Button"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
	if strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("a page with an unknown variant stays loaded: %s", kept)
	}
}

// A Button whose icon is set is drawn with the icon before its label, and a size that the set does not have is refused by name.
func TestADeclaredButtonWithAnIconIsDrawnAndAnUnknownSizeIsRefused(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Button","label":"Add","command":"core.settings.open","icon":"plus"},` +
		`{"component":"Button","label":"Big","command":"core.settings.open","size":"lg"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 1: size lg is not a size of Button"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
	if strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("a page with an unknown size stays loaded: %s", kept)
	}
}

// A Search is refused by name when it names no command, since the search runs its command with the query (docs/spec/settings.md#controls).
func TestADeclaredSearchWithoutACommandIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Search","label":"Find","placeholder":"설정 찾기"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component Search needs a command"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
	if strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("a page with a Search without a command stays loaded: %s", kept)
	}
}

// A shortcut belongs to a Search alone, so a Toggle that names one is refused by name and not drawn with the hint dropped.
func TestADeclaredShortcutOnAToggleIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"On","key":"on","command":"decl.on","shortcut":"decl.find"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component Toggle takes no shortcut"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
	if strings.Contains(string(kept), `"id":"decl"`) {
		t.Fatalf("a page with a shortcut on a Toggle stays loaded: %s", kept)
	}
}

// A component of the set that only core pages compose, such as the toast or the menu, is not an item of a plugin page, as the reader of
// plugin.json refuses it, so mygo refuses it as outside the component set and never as a component that it does not draw yet.
// A valid Search is accepted, and a Search without a command is refused by name, so its command is never dropped (docs/spec/settings.md#controls).
func TestADeclaredSearchIsDrawnWithItsCommandAndShortcut(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{
			{Component: "Search", Label: "Find", Command: "core.settings-tab.find", Placeholder: "설정 찾기", Shortcut: "core.settings-tab.find.focus"},
		}},
	}}
	if err := checkDrawn("probe", page); err != nil {
		t.Fatalf("a valid Search is refused: %v", err)
	}
	page.Sections[0].Items[0].Command = ""
	err := checkDrawn("probe", page)
	if err == nil || !strings.Contains(err.Error(), "Search") || !strings.Contains(err.Error(), "command") {
		t.Fatalf("a Search without a command error = %v; want it to name Search and command", err)
	}
}

// A shortcut on a component other than Search is refused by name, so no value of a declaration is dropped.
func TestADeclaredPageRefusesASearchFieldOnAnotherComponent(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{{Component: "Toggle", Label: "Dim", Key: "dim", Shortcut: "x"}}},
	}}
	err := checkDrawn("probe", page)
	if err == nil || !strings.Contains(err.Error(), "Toggle") {
		t.Fatalf("a Toggle with a shortcut error = %v; want it to name Toggle", err)
	}
}

func TestAPluginPageWithACoreOnlyComponentIsRefusedAsOutsideTheSet(t *testing.T) {
	for _, component := range []string{"Toast", "ChipOpen", "Menu", "PageHead", "Pane"} {
		installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
			`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
			`{"component":"` + component + `","label":"D"}]}]}]}}]}`)
		_, refused, err := dropUndrawn(installed)
		if err != nil {
			t.Fatalf("dropUndrawn returned %v", err)
		}
		want := "settings: plugin decl page main item 0: component " + component + " is not in the component set"
		if len(refused) != 1 || refused[0].Error() != want {
			t.Errorf("refusals are %v; want exactly %q", refused, want)
		}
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

// A plugin whose settings page names a component that is not in the component set is refused alone, by name.
func TestAPluginPageWithAnUnknownComponentIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Dial","label":"D","key":"dial"}]}]}]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component Dial is not in the component set"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}
