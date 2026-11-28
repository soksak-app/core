package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// drawsLabel reports whether an element of the tree is drawn with the label.
func drawsLabel(nodes []ui.ElementNode, label string) bool {
	for _, node := range nodes {
		if node.Label == label || drawsLabel(node.Children, label) {
			return true
		}
	}
	return false
}

// The back link of a page that Installed opened reads the name of the section installed of the page Installed, as the design does (docs/spec/settings.md#plugin-page).
func TestTheBackLinkOfAnInstalledPluginPageNamesInstalled(t *testing.T) {
	document := `{"plugins":[{"id":"decl","package":"decl","version":"1.0.0","folder":"/installed/plugin","manifest":{"maker": "acme", "id":"decl","name":"Name of decl",` +
		`"description":"The description of decl in its manifest.","mark":"m","icon":"<path d=\"M1 1h14\"/>","surface":{"composition":{"kind":"view","page":"a.html"}}}}]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:decl")
	if !drawsLabel(f.tester.ElementTree(), "‹ 설치된 플러그인") {
		t.Error("the back link of the page of decl does not read ‹ 설치된 플러그인")
	}
}
