package workbench_test

import (
	"slices"
	"testing"
)

// core.settings-tab.browse opens the page Browse from any page, with no chosen plugin and no find text, as the browse button of a plugin page
// of a search result runs it (docs/spec/settings.md#browse).
func TestTheBrowseCommandOpensTheBrowsePage(t *testing.T) {
	f := browseFixture(t, []string{"zzz", "aaa", "mmm"}, "zzz")
	f.run("core.settings-tab.nav", map[string]string{"page": "look"})
	f.run("core.settings-tab.find", map[string]string{"query": "x"})
	f.run("core.settings-tab.browse", map[string]string{"query": "mmm"})
	status := f.tabStatus()
	if status.Page != "browse" || status.Plugin != nil || status.Find != "" {
		t.Fatalf("the browse command shows page %q, plugin %v, find %q, want browse, no plugin, no find", status.Page, status.Plugin, status.Find)
	}
	if want := []string{"mmm"}; !slices.Equal(status.Listed, want) {
		t.Fatalf("the browse page lists %v, want %v", status.Listed, want)
	}
}
