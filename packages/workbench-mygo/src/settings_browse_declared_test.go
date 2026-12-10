package workbench

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"
)

// browseModel builds the page Browse on a shell of the declared catalog whose browse page the change edits, with a registry that lists
// the plugins p00 to p<count-1>, none installed, and returns its model.
func browseModel(t *testing.T, count int, change func(page map[string]any)) *settingsModel {
	t.Helper()
	model, _ := browseShell(t, count, change)
	return model
}

// browseShell builds the page Browse as browseModel does, and returns its model and its shell.
func browseShell(t *testing.T, count int, change func(page map[string]any)) (*settingsModel, *Shell) {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	for i, raw := range store.Catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != "browse" {
			continue
		}
		change(page)
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		store.Catalog.SettingsPages[i] = edited
	}
	plugins := make([]string, 0, count)
	for i := 0; i < count; i++ {
		plugins = append(plugins, fmt.Sprintf(`{"id":"p%02d","package":"plugin-p%02d","name":"P%02d","description":"About p%02d.","license":"MIT",`+
			`"repository":"","maker":"acme","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":"^1.0.0"},`+
			`"sidecars":{}}]}`, i, i, i, i))
	}
	state := `{"core":"1.0.0","registry":"file:///registry/index.json","index":{"format":3,"plugins":[` + strings.Join(plugins, ",") +
		`],"sidecars":[],"packs":[],"revoked":{"plugins":[],"sidecars":[]},"error":null},"installed":{"format":1,"plugins":{},"sidecars":{}},` +
		`"folders":0,"firstRun":false,"starter":null,"held":[]}`
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	s.settingsState.page = "browse"
	s.pluginOperations = NewPluginOperations(nil, nil, func() []LoadedPlugin { return nil }, func() map[string]bool { return nil },
		func() map[string]string { return nil }, func() {})
	s.pluginOperations.state = &PluginsState{}
	if err := json.Unmarshal([]byte(state), s.pluginOperations.state); err != nil {
		t.Fatal(err)
	}
	if message := s.pluginOperations.Status().Error; message != nil {
		t.Fatalf("the plugin state of the fixture is refused: %s", *message)
	}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildBrowse(b); err != nil {
		t.Fatalf("the page Browse is refused: %v", err)
	}
	return b.model, s
}

// browseSection is the one section of the declared page browse.
func browseSection(page map[string]any) map[string]any {
	return page["sections"].([]any)[0].(map[string]any)
}

// commandOfControl is the command of the first control of the model with the element name, and "" when no control has it.
func commandOfControl(model *settingsModel, name string) string {
	for _, group := range model.groups {
		for _, row := range group.rows {
			// A row of Browse holds its name button apart from its controls (settingsPluginName).
			controls := row.controls
			if row.catalogName != nil {
				controls = append([]*SettingsControl{row.catalogName}, controls...)
			}
			for _, control := range controls {
				if control.Name == name && control.Command != nil {
					return control.Command.Name
				}
			}
		}
	}
	return ""
}

// The page Browse is drawn from its declaration in workbench.json: the label of its section, whose group draws no description as the design
// draws none, the head of its BrowseHead item and the rows of its BrowseRow item (docs/spec/settings.md#special-components).
func TestThePageBrowseIsDrawnFromItsDeclaration(t *testing.T) {
	model := browseModel(t, 3, func(map[string]any) {})
	if len(model.groups) != 1 || model.groups[0].name != "플러그인 찾아보기" || model.groups[0].text != "" {
		t.Fatalf("the groups of Browse are %+v; want the declared section 플러그인 찾아보기 without a description", model.groups)
	}
	if commandOfControl(model, "core.settings-tab.browse-search") == "" || len(model.listed) != 3 {
		t.Fatalf("the page Browse draws the search %q and the rows %v", commandOfControl(model, "core.settings-tab.browse-search"), model.listed)
	}
	model = browseModel(t, 3, func(page map[string]any) {
		browseSection(page)["label"] = "선언된 묶음"
		browseSection(page)["items"] = browseSection(page)["items"].([]any)[1:]
	})
	if len(model.groups) != 1 || model.groups[0].name != "선언된 묶음" || model.groups[0].text != "" {
		t.Fatalf("the groups of Browse are %+v; want the declared section 선언된 묶음", model.groups)
	}
	if commandOfControl(model, "core.settings-tab.browse-search") != "" || len(model.listed) != 3 {
		t.Fatalf("without its BrowseHead item the page draws the search %q and the rows %v", commandOfControl(model, "core.settings-tab.browse-search"), model.listed)
	}
}

// The head and the rows of Browse run the commands that their items declare, by position: the head its one command, the rows the install,
// the plugin page and the next rows (docs/spec/settings.md#special-components).
func TestTheHeadAndTheRowsOfBrowseRunTheirDeclaredCommands(t *testing.T) {
	model := browseModel(t, 35, func(page map[string]any) {
		items := browseSection(page)["items"].([]any)
		items[0].(map[string]any)["commands"] = []any{"core.settings-tab.search"}
		items[1].(map[string]any)["commands"] = []any{"core.plugins.update", "core.settings-tab.nav", "core.settings-tab.filter"}
	})
	for name, want := range map[string]string{
		"core.settings-tab.browse-search":   "core.settings-tab.search",
		"core.settings-tab.browse-category": "core.settings-tab.search",
		"core.settings-tab.browse-maker":    "core.settings-tab.search",
		"core.settings-tab.browse-sort":     "core.settings-tab.search",
		"core.settings-tab.browse-hide":     "core.settings-tab.search",
		"core.settings-tab.browse-row":      "core.settings-tab.nav",
		"core.settings-tab.plugins.action":  "core.plugins.update",
		"core.settings-tab.browse-more":     "core.settings-tab.filter",
	} {
		if got := commandOfControl(model, name); got != want {
			t.Errorf("the control %s runs %q; want the declared command %s", name, got, want)
		}
	}
}

// The head of Browse shows the description of the design with the catalog count, as the group of the page draws none
// (docs/spec/settings.md#browse).
func TestTheHeadOfBrowseShowsTheDescriptionWithTheCatalogCount(t *testing.T) {
	_, s := browseShell(t, 3, func(map[string]any) {})
	if got, want := s.pageHeadDescription(), "카탈로그 3개. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다."; got != want {
		t.Fatalf("the head of Browse shows the description %q; want %q", got, want)
	}
}

// A plugin whose settings page names BrowseHead is refused alone, by name: BrowseHead reads the core statuses of the catalog, which a
// plugin item cannot declare (docs/spec/settings.md#declarations). The criterion changes to this refusal under F1380.
func TestAPluginPageWithBrowseItemsIsRefusedByName(t *testing.T) {
	page := `{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"BrowseHead","label":"Head","source":"core.plugins","commands":["core.settings-tab.browse"]},` +
		`{"component":"BrowseRow","label":"Rows","source":"core.plugins","commands":["core.plugins.install","core.settings-tab.plugin","core.settings-tab.browse"]}]}]}`
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` + page + `]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component BrowseHead reads a core status and is not allowed on a plugin page"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// The head of a core page takes its title from the declared title of its settingsPages entry (docs/spec/settings.md#page-head).
func TestTheHeadOfBrowseTakesItsTitleFromTheDeclaration(t *testing.T) {
	_, s := browseShell(t, 3, func(page map[string]any) { page["title"] = "시험 제목" })
	if got, want := s.pageHeadTitle(), "시험 제목"; got != want {
		t.Fatalf("the head of Browse shows the title %q; want the declared title %q", got, want)
	}
}

// The head of a core page takes its description from the declared description, with <N> replaced by the catalog count.
func TestTheHeadOfBrowseTakesItsDescriptionFromTheDeclaration(t *testing.T) {
	_, s := browseShell(t, 3, func(page map[string]any) { page["description"] = "시험 <N>개." })
	if got, want := s.pageHeadDescription(), "시험 3개."; got != want {
		t.Fatalf("the head of Browse shows the description %q; want the declared description %q", got, want)
	}
}
