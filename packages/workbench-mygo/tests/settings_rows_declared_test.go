package workbench_test

import (
	"encoding/json"
	"os"
	"slices"
	"testing"
)

// declaredCoreItem is a keyed item of a section of a core page of settingsPages, the one declaration of the pages
// (docs/spec/settings.md#search).
type declaredCoreItem struct {
	page, section string
	key, label    string
	description   string
}

// declaredCorePages reads the pages of the menu group settings and their keyed items from the declaration: each item with a key, or with
// a command for the debug switch, is a row of the search.
func declaredCorePages(t *testing.T) ([]string, map[string][]string, []declaredCoreItem) {
	t.Helper()
	raw, err := os.ReadFile("../src/workbench.json")
	if err != nil {
		t.Fatal(err)
	}
	var declaration struct {
		SettingsMenu []struct {
			ID    string   `json:"id"`
			Pages []string `json:"pages"`
		} `json:"settingsMenu"`
		SettingsPages []struct {
			ID       string `json:"id"`
			Sections []struct {
				ID    string `json:"id"`
				Items []struct {
					Key         string `json:"key"`
					Command     string `json:"command"`
					Label       string `json:"label"`
					Description string `json:"description"`
				} `json:"items"`
			} `json:"sections"`
		} `json:"settingsPages"`
	}
	if err := json.Unmarshal(raw, &declaration); err != nil {
		t.Fatal(err)
	}
	var menu []string
	for _, group := range declaration.SettingsMenu {
		if group.ID == "settings" {
			menu = group.Pages
		}
	}
	sections := map[string][]string{}
	var items []declaredCoreItem
	for _, page := range declaration.SettingsPages {
		if !slices.Contains(menu, page.ID) {
			continue
		}
		for _, section := range page.Sections {
			sections[page.ID] = append(sections[page.ID], section.ID)
			for _, item := range section.Items {
				key := item.Key
				if key == "" {
					key = item.Command
				}
				if key != "" {
					items = append(items, declaredCoreItem{page: page.ID, section: section.ID, key: key, label: item.Label, description: item.Description})
				}
			}
		}
	}
	return menu, sections, items
}

// TestASearchForTheDrawnLabelOfEachCoreRowMatchesThatRow finds the label and the description of each keyed item of the core pages and
// expects its key among the matched settings, so the search names what the page draws.
func TestASearchForTheDrawnLabelOfEachCoreRowMatchesThatRow(t *testing.T) {
	_, _, items := declaredCorePages(t)
	f := newShell(t, &storedHost{})
	f.click("core.chrome.settings", "")
	for _, item := range items {
		queries := []string{item.label}
		if item.description != "" {
			queries = append(queries, item.description)
		}
		for _, query := range queries {
			f.run("core.settings-tab.find", map[string]any{"query": query})
			results := f.modal().Results
			if results == nil || !slices.Contains(results.Settings, item.key) {
				t.Fatalf("the query %q of %s %s does not match it", query, item.page, item.key)
			}
		}
	}
}

// TestNavTakesEachDeclaredSectionOfAPageAsItsGroup runs core.settings-tab.nav with each declared section id of each core page, and an
// undeclared group is refused.
func TestNavTakesEachDeclaredSectionOfAPageAsItsGroup(t *testing.T) {
	menu, sections, _ := declaredCorePages(t)
	f := newShell(t, &storedHost{})
	f.click("core.chrome.settings", "")
	for _, page := range menu {
		for _, group := range sections[page] {
			if err := f.runQuiet("core.settings-tab.nav", map[string]any{"page": page, "group": group}); err != nil {
				t.Fatalf("nav to %s %s: %v", page, group, err)
			}
			if got := f.modal().Page; got != page {
				t.Fatalf("nav to %s %s shows the page %s", page, group, got)
			}
		}
	}
	if err := f.runQuiet("core.settings-tab.nav", map[string]any{"page": "behavior", "group": "card"}); err == nil {
		t.Fatal("nav to the undeclared group card of behavior is accepted")
	}
}

// TestTheBehaviorPageDrawsItsDeclaredRowsAndDisablesADependentRowWhileItsParentIsOff opens the page Behavior with each parent switch off and
// expects the declared rows in order, the dependent control disabled, and the two choices of viewProcess that the store accepts.
func TestTheBehaviorPageDrawsItsDeclaredRowsAndDisablesADependentRowWhileItsParentIsOff(t *testing.T) {
	_, _, items := declaredCorePages(t)
	var want []string
	for _, item := range items {
		if item.page == "behavior" {
			want = append(want, item.key)
		}
	}
	f := newShell(t, &storedHost{common: map[string]any{"memorySaver": false, "autoDismissProblemToasts": false}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	status := f.modal()
	var drawn []string
	for _, row := range status.Rows {
		drawn = append(drawn, row.Key)
	}
	if !slices.Equal(drawn, want) {
		t.Fatalf("the page 동작 draws the rows %q, want %q", drawn, want)
	}
	for _, child := range []string{"memorySaverDelay", "problemToastDismissSeconds"} {
		found := false
		for _, control := range status.Controls {
			if control.Key != nil && *control.Key == child {
				found = true
				if !control.Disabled {
					t.Fatalf("the control %s of %s is enabled while its parent is off", control.Name, child)
				}
			}
		}
		if !found {
			t.Fatalf("the page 동작 draws no control of %s", child)
		}
	}
	for _, control := range status.Controls {
		if control.Key != nil && *control.Key == "viewProcess" && len(control.Options) > 0 && len(control.Options) != 2 {
			t.Fatalf("viewProcess shows the options %q, not the two choices of the store", control.Options)
		}
	}
}
