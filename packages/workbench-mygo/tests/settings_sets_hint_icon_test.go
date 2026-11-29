package workbench_test

import (
	"strings"
	"testing"
)

// TestTheCreateSetButtonDrawsThePlusIcon checks that the button 새 세트 of the page Sidebar sets draws the declared icon settings-plus
// before its label (docs/spec/settings.md#sidebar-sets).
func TestTheCreateSetButtonDrawsThePlusIcon(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.create" && control.Key != nil && *control.Key == "sets:create" {
			if control.Icon != "settings-plus" {
				t.Fatalf("the button 새 세트 draws icon %q, want settings-plus", control.Icon)
			}
			return
		}
	}
	t.Fatal("the button 새 세트 is not drawn on the page Sidebar sets")
}

// TestTheAddSectionOptionsShowThePluginIdAsTheirHint checks that opening the select 섹션 추가… draws the plugin id of each option after
// the option's name, as its hint (docs/spec/settings.md#sidebar-sets).
func TestTheAddSectionOptionsShowThePluginIdAsTheirHint(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	var first string
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.add" && control.Key != nil && *control.Key == "add:set-2" && len(control.Options) > 0 {
			first = control.Options[0]
		}
	}
	if first == "" {
		t.Fatal("the select 섹션 추가… of the edited set has no option")
	}
	plugin, _, _ := strings.Cut(first, ".")
	f.click("core.settings-tab.add", "add:set-2")
	for _, text := range f.tester.Texts() {
		if text == plugin {
			return
		}
	}
	t.Fatalf("the options do not show the plugin id %q as a hint; the texts are %q", plugin, f.tester.Texts())
}
