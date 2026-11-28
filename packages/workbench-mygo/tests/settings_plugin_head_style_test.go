package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// pluginHeadNameOf returns the name of the plugin page head: the text right of the navigation menu at the top of the page.
func pluginHeadNameOf(ns []ui.ElementNode, name string) (ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Text == name && n.Bounds.X > 200 && n.Bounds.Y < 200 {
			return n, true
		}
		if got, ok := pluginHeadNameOf(n.Children, name); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// The name and the description of a plugin page head have no rule of their own in the design (.plug-h-t and .plug-h-d), so each inherits
// the 12.5 points of the tab, the name at the regular weight and the description in the foreground color.
func TestThePluginPageHeadNameInheritsTheTabText(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:acme")
	name, ok := pluginHeadNameOf(f.tester.ElementTree(), "Acme")
	if !ok {
		t.Fatal("the plugin page head holds no name Acme")
	}
	if name.FontSize != 12.5 {
		t.Errorf("the plugin head name is %v points, the design gives 12.5", name.FontSize)
	}
	if name.FontWeight != 0 {
		t.Errorf("the plugin head name has weight %d, the design gives the regular weight", name.FontWeight)
	}
	about, ok := pluginHeadNameOf(f.tester.ElementTree(), "the files")
	if !ok {
		t.Fatal("the plugin page head holds no description the files")
	}
	if about.FontSize != 12.5 {
		t.Errorf("the plugin head description is %v points, the design gives 12.5", about.FontSize)
	}
}
