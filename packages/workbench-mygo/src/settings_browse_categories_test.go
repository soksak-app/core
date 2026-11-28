package workbench

import (
	"slices"
	"testing"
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
// catalog in key order.
func TestBrowseCategoryChoicesAreAllThenTheCatalogCategories(t *testing.T) {
	catalog := &SettingsCatalog{CategoryLabels: map[string]string{"web": "브라우저·웹", "agent": "에이전트", "git": "git·협업"}}
	if got, want := catalog.BrowseCategories(), []string{"all", "agent", "git", "web"}; !slices.Equal(got, want) {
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
