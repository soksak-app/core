package workbench_test

import (
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// exposedNames returns the sorted names of the exposed elements of the settings tab in nodes, each once. The chip core.settings-tab.chip
// stands in the window chrome beside the project tabs, outside the tab.
func exposedNames(nodes []ui.ElementNode) []string {
	seen := map[string]bool{}
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if exposed, ok := node.Key.(workbench.Exposed); ok && strings.HasPrefix(exposed.Name, "core.settings-tab.") && exposed.Name != "core.settings-tab.chip" {
				seen[exposed.Name] = true
			}
			walk(node.Children)
		}
	}
	walk(nodes)
	names := make([]string, 0, len(seen))
	for name := range seen {
		names = append(names, name)
	}
	slices.Sort(names)
	return names
}

// The controls of the status core.settings-tab are the exposed elements of the tab, each with its element name, as the page lists every
// element of the tab (docs/spec/settings.md#status); a check reads the same names on each host.
func TestTheControlsOfTheSettingsStatusAreTheExposedElementsOfEachPage(t *testing.T) {
	f := opened(t)
	for _, page := range []string{"look", "workspace", "sets", "behavior", "agents", "diag", "installed", "browse"} {
		f.run("core.settings-tab.nav", map[string]any{"page": page})
		seen := map[string]bool{}
		for _, control := range f.modal().Controls {
			if control.Name == "" {
				t.Errorf("page %s: the status holds a control without an element name, labeled %q", page, control.Label)
				continue
			}
			seen[control.Name] = true
		}
		status := make([]string, 0, len(seen))
		for name := range seen {
			status = append(status, name)
		}
		slices.Sort(status)
		drawn := exposedNames(f.tester.ElementTree())
		var missing, extra []string
		for _, name := range drawn {
			if !seen[name] {
				missing = append(missing, name)
			}
		}
		for _, name := range status {
			if !slices.Contains(drawn, name) {
				extra = append(extra, name)
			}
		}
		if len(missing) > 0 || len(extra) > 0 {
			t.Errorf("page %s: drawn elements missing from the status %q, status controls not drawn %q", page, missing, extra)
		}
	}
}
