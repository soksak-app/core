package workbench_test

import (
	"slices"
	"testing"
)

// The page head of Installed shows the title Installed plugins, and that of Browse the title Browse plugins, as the web tab and the design
// draw them; the menu keeps the item names Installed and Browse (docs/spec/settings.md#installed, docs/spec/settings.md#browse).
func TestTheHeadsOfThePluginListPagesShowTheirTitles(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	for _, page := range []struct{ id, title string }{{"installed", "설치된 플러그인"}, {"browse", "플러그인 찾아보기"}} {
		f.run("core.settings-tab.nav", map[string]any{"page": page.id})
		f.settle()
		// The title of the page head is drawn at set-head-title, 16 points; the same text elsewhere on the page is smaller.
		if sizes := textSizesOf(f.tester.ElementTree(), page.title); !slices.Contains(sizes, 16) {
			t.Fatalf("the page %s shows the text %s at the sizes %v, without the 16 point title of the page head", page.id, page.title, sizes)
		}
	}
}
