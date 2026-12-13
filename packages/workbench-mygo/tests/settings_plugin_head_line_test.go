package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The name line of a row of Installed is a wrapping flex line at least set-plugin-lab-min-h high, set-plugin-meta-gap above the meta line.
// WebKit stretches the line of a wrapping flex container to the height of the container (align-content: normal), so the name and the
// badges stand in the middle of the whole name line; a line of the height of its tallest item put them 1 higher on mygo
// (docs/spec/settings.md#installed).
func TestTheNameOfAnInstalledRowStandsInTheMiddleOfTheNameLine(t *testing.T) {
	f := projectWithPlugins(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the declaration has no metric %s", name)
		}
		return float32(value)
	}
	// The name and the meta line are the text elements of the row Acme at their sizes: the row itself carries the name as its label.
	textOf := func(label string, size float32) ui.Rect {
		var found *ui.Rect
		var walk func(nodes []ui.ElementNode)
		walk = func(nodes []ui.ElementNode) {
			for _, node := range nodes {
				if found == nil && node.Label == label && math.Abs(float64(node.FontSize-size)) < 0.01 && len(node.Children) == 0 {
					bounds := node.Bounds
					found = &bounds
				}
				walk(node.Children)
			}
		}
		// The menu names the plugin too (docs/spec/settings.md#menu), so the search stays in the pane.
		walk(exposedNodeOf(f, "core.settings-tab.pane", "").Children)
		if found == nil {
			t.Fatalf("Installed has no text %q at %v", label, size)
		}
		return *found
	}
	name := textOf("Acme", metric("set-text"))
	meta := textOf("acme", metric("set-text-xs"))
	line := metric("set-plugin-lab-min-h")
	// The meta line is the paragraph settingsPluginMeta, whose box holds set-plugin-meta-gap as its top padding.
	top := meta.Y - line
	if want := top + (line-name.H)/2; math.Abs(float64(name.Y-want)) > 0.01 {
		t.Fatalf("the name stands at %v in the name line at %v, want %v in the middle of the line of %v", name.Y, top, want, line)
	}
}
