package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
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
	if !drawsLabel(f.tester.ElementTree(), "설치된 플러그인") {
		t.Error("the back link of the page of decl does not read 설치된 플러그인")
	}
}

// The back link of a plugin page is the design link .vs-link.bl-back: the icon settings-left and the text in the accent color at
// set-text-sm, set-back-pad-y above and below the line, and no border or fill (docs/design/settings-projects-plugins.html; docs/spec/settings.md#plugin-page).
func TestTheBackLinkIsTheDesignLinkInTheAccent(t *testing.T) {
	document := `{"plugins":[{"id":"decl","package":"decl","version":"1.0.0","folder":"/installed/plugin","manifest":{"maker": "acme", "id":"decl","name":"Name of decl",` +
		`"description":"The description of decl in its manifest.","mark":"m","icon":"<path d=\"M1 1h14\"/>","surface":{"composition":{"kind":"view","page":"a.html"}}}}]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:decl")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	size := float32(declared.ChromeNumber("set-text-sm", "px"))
	pad := float32(declared.ChromeNumber("set-back-pad-y", "px"))
	line := float32(declared.ChromeNumber("line-height", ""))
	back := f.box("core.settings-tab.back", "plugin-back")
	if want := size*line + 2*pad; back.H < want-1 || back.H > want+1 {
		t.Errorf("the back link is %v high, want the line %v and the padding %v above and below", back.H, size*line, pad)
	}
	palette := f.palette()
	accent, fill := 0, 0
	for y := back.Y; y < back.Y+back.H; y++ {
		for x := back.X; x < back.X+back.W; x++ {
			pixel := f.pixelOf(x, y)
			if near(pixel, opaque(palette.Rail)) {
				accent++
			}
			if near(pixel, opaque(palette.Bg4)) || near(pixel, opaque(palette.Edge)) {
				fill++
			}
		}
	}
	if accent == 0 {
		t.Error("the back link draws no pixel in the accent color")
	}
	if fill != 0 {
		t.Errorf("the back link draws %d pixels of a button fill or border", fill)
	}
	if !drawsLabel(f.tester.ElementTree(), "설치된 플러그인") {
		t.Error("the back link does not read 설치된 플러그인")
	}
}
