package workbench_test

import (
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The description of a plugin page is settingsPageDescription of the spec: one paragraph, the element core.settings-tab.plugins.about,
// whose line breaks stay inside it, at set-text-sm (12) (docs/spec/settings.md#page-head, F1987-7.27).
func TestTheDescriptionOfAPluginPageIsOneParagraphThatKeepsItsLineBreaks(t *testing.T) {
	stored := acme()
	stored.installed = strings.Replace(acmeDocument, `"description":"the files"`, `"description":"the files\n\n  and the folders"`, 1)
	stored.pluginHost().plugins = map[string]map[string]any{"acme": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
	f.settle()
	var about []ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, n := range nodes {
			if e, ok := n.Key.(workbench.Exposed); ok && e.Name == "core.settings-tab.plugins.about" {
				about = append(about, n)
			}
			walk(n.Children)
		}
	}
	walk(f.tester.ElementTree())
	if len(about) != 1 {
		t.Fatalf("the plugin head holds %d description elements, want one paragraph", len(about))
	}
	if about[0].Role != ui.RoleParagraph || about[0].Text != "the files\nand the folders" {
		t.Errorf("the description is %v %q, want the paragraph %q", about[0].Role, about[0].Text, "the files\nand the folders")
	}
	if about[0].FontSize != 12 {
		t.Errorf("the description is %v points, the design gives set-text-sm (12)", about[0].FontSize)
	}
}
