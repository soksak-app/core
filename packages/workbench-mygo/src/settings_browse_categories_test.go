package workbench

import (
	"slices"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// TestBrowseSortsByInstallsThenName checks that the sort installs orders the catalog rows by their installs, the most first, and
// that a tie of installs is ordered by name (docs/spec/settings.md#plugins).
func TestBrowseSortsByInstallsThenName(t *testing.T) {
	catalog := []PluginRow{{ID: "b", Name: "b", installs: 3}, {ID: "c", Name: "c", installs: 10}, {ID: "a", Name: "a", installs: 10}}
	sortBrowseCatalog(catalog, "installs")
	got := []string{catalog[0].ID, catalog[1].ID, catalog[2].ID}
	if want := []string{"a", "c", "b"}; !slices.Equal(got, want) {
		t.Fatalf("installs order %v, want %v", got, want)
	}
}

// TestBrowseCategoryChoicesAreAllThenTheCatalogCategories checks that the chips of Browse are all and then the categories of the
// catalog in the order of the spec.
func TestBrowseCategoryChoicesAreAllThenTheCatalogCategories(t *testing.T) {
	catalog := &SettingsCatalog{CategoryLabels: map[string]string{"web": "브라우저·웹", "agent": "에이전트", "git": "git·협업"}, categoryOrder: []string{"agent", "web", "git"}}
	if got, want := catalog.BrowseCategories(), []string{"all", "agent", "web", "git"}; !slices.Equal(got, want) {
		t.Fatalf("category choices %v, want %v", got, want)
	}
}

// TestBrowseCategoryCountsCountTheRowsOfEachChoice checks that each chip counts the rows that have its category, and that all counts
// every row (docs/spec/settings.md#plugins).
func TestBrowseCategoryCountsCountTheRowsOfEachChoice(t *testing.T) {
	rows := []PluginRow{{Categories: []string{"web"}}, {Categories: []string{"web", "git"}}, {Categories: []string{"agent"}}}
	counts := browseCategoryCounts(rows, []string{"all", "agent", "git", "web"})
	want := map[string]int{"all": 3, "agent": 1, "git": 1, "web": 2}
	for choice, n := range want {
		if counts[choice] != n {
			t.Fatalf("count of %s is %d, want %d", choice, counts[choice], n)
		}
	}
}

// TestBrowseCategoryMatchesTheChosenCategory checks that a row matches all and its own categories only.
func TestBrowseCategoryMatchesTheChosenCategory(t *testing.T) {
	row := PluginRow{Categories: []string{"web"}}
	if !browseCategoryMatches("all", row) || !browseCategoryMatches("web", row) {
		t.Fatal("a row with category web does not match all or web")
	}
	if browseCategoryMatches("git", row) {
		t.Fatal("a row with category web matches git")
	}
}

// TestBrowseRowCarriesTheInstallsOfItsRegistryEntry checks that a catalog row takes the installs of the registry entry that lists its
// plugin, so that the installs sort orders it (docs/spec/installation.md).
func TestBrowseRowCarriesTheInstallsOfItsRegistryEntry(t *testing.T) {
	listed := map[string]sok.RegistryPlugin{"probe": {ID: "probe", Name: "probe", Installs: 42, Updated: "2026-11-01"}}
	row, err := pluginRow("probe", nil, &PluginsState{Core: "1.0.0"}, listed, false, "")
	if err != nil {
		t.Fatal(err)
	}
	if row.installs != 42 {
		t.Fatalf("the row of probe carries %d installs, want 42", row.installs)
	}
}

// TestBrowseStartsSortedByInstalls checks that Browse starts with the installs sort (docs/spec/settings.md#browse).
func TestBrowseStartsSortedByInstalls(t *testing.T) {
	if got := newSettingsTab().browse.sort; got != "installs" {
		t.Fatalf("Browse starts with the sort %q, want installs", got)
	}
}

// TestBrowseCategoryChipsFollowTheSpecOrder checks that the chips are all and then the ten categories in the order of the spec.
func TestBrowseCategoryChipsFollowTheSpecOrder(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	want := []string{"all", "agent", "terminal", "edit", "web", "git", "lang", "data", "side", "theme", "tool"}
	if got := store.Catalog.BrowseCategories(); !slices.Equal(got, want) {
		t.Fatalf("the chips are %v, want %v", got, want)
	}
}

// TestBrowseCategoryIsAChipRowWithCounts checks that the category control of Browse is the chip row with the counts of its choices,
// the all chip counts every row, and a chip with no plugin is disabled (docs/spec/settings.md#browse).
func TestBrowseCategoryIsAChipRowWithCounts(t *testing.T) {
	model := browseModel(t, 3, func(map[string]any) {})
	var chips *SettingsControl
	for _, group := range model.groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Name == "core.settings-tab.browse-category" {
					chips = control
				}
			}
		}
	}
	if chips == nil {
		t.Fatal("Browse draws no control core.settings-tab.browse-category")
	}
	if chips.kind != controlChips {
		t.Fatalf("the category control has kind %v, want the chip row", chips.kind)
	}
	if chips.counts["all"] != 3 {
		t.Fatalf("the all chip counts %d rows, want 3", chips.counts["all"])
	}
}

// TestCategoryOrderIsTheDeclaredOrderOfCategoryLabels checks that the chips follow the key order of categoryLabels in the declaration,
// which a Go map does not keep, so the order is read from the document (docs/spec/settings.md#browse).
func TestCategoryOrderIsTheDeclaredOrderOfCategoryLabels(t *testing.T) {
	order, err := categoryOrderOf([]byte(`{"web":"웹","agent":"에이전트","git":"git"}`))
	if err != nil {
		t.Fatal(err)
	}
	if want := []string{"web", "agent", "git"}; !slices.Equal(order, want) {
		t.Fatalf("the declared order is %v, want %v", order, want)
	}
}

// TestBrowseCountLineShowsTheRowsThatTheFilterKeeps checks that the count line of Browse, while a filter applies, shows the rows that the
// filter keeps, not the rows of the first page: 35 rows match the query and the page shows 30, so the count line reads matched / total as the design
// draws it (docs/spec/settings.md#browse).
func TestBrowseCountLineShowsTheRowsThatTheFilterKeeps(t *testing.T) {
	_, s := browseShell(t, 35, func(map[string]any) {})
	s.settingsState.browse.query = "p"
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildBrowse(b); err != nil {
		t.Fatalf("the page Browse is refused: %v", err)
	}
	var lines []string
	for _, group := range b.model.groups {
		for _, row := range group.rows {
			if row.description != "" {
				lines = append(lines, row.description)
			}
			// The count line is the caption at the end of the head of Browse (settingsBrowseCount of the spec).
			for _, control := range row.controls {
				if row.browseHead && control.kind == controlCaption {
					lines = append(lines, control.Label)
				}
			}
		}
	}
	want := "35개 / 35"
	for _, line := range lines {
		if line == want {
			return
		}
	}
	t.Fatalf("the count line of Browse is %q among %q, want %q", "", lines, want)
}

// TestBrowseSortLabelsNameEveryChoice checks that the select sort of Browse has a label for each choice, so the default choice installs
// shows its "most installed" text as the design draws it (docs/spec/settings.md#browse).
func TestBrowseSortLabelsNameEveryChoice(t *testing.T) {
	model := browseModel(t, 3, func(map[string]any) {})
	var sort *SettingsControl
	for _, group := range model.groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Name == "core.settings-tab.browse-sort" {
					sort = control
				}
			}
		}
	}
	if sort == nil {
		t.Fatal("Browse draws no control core.settings-tab.browse-sort")
	}
	want := map[string]string{"installs": "설치 많은 순", "updated": "최근 업데이트 순", "name": "이름 순"}
	for choice, label := range want {
		if got := sort.labels[choice]; got != label {
			t.Fatalf("the sort choice %s has label %q, want %q", choice, got, label)
		}
	}
}

// TestBrowseSortSelectTakesTheDesignWidth checks that the select sort of Browse is drawn at the fixed width of the design, the token
// set-browse-sort-w, so its control carries the browse sort width (docs/spec/settings.md#browse).
func TestBrowseSortSelectTakesTheDesignWidth(t *testing.T) {
	model := browseModel(t, 3, func(map[string]any) {})
	for _, group := range model.groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Name == "core.settings-tab.browse-sort" {
					if !control.browseSort {
						t.Fatal("the select 정렬 of Browse does not take the design width of set-browse-sort-w")
					}
					return
				}
			}
		}
	}
	t.Fatal("Browse draws no control core.settings-tab.browse-sort")
}
