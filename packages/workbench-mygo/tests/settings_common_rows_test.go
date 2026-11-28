package workbench_test

import (
	"slices"
	"strings"
	"testing"
)

// The menu lists a plugin item only for a loaded and enabled plugin that declares settings or accounts; a disabled plugin is not listed
// (docs/spec/settings.md#menu).
func TestTheMenuListsNoDisabledPlugin(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": false, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	if f.has("core.settings-tab.plugin-item", "plugin:zzz") {
		t.Fatal("the menu lists the disabled plugin zzz")
	}
}

// The scope segment names the project and counts its overrides: the global segment, then <project> · <n> (docs/spec/settings.md#page-head).
func TestTheScopeSegmentNamesTheProjectAndCountsItsOverrides(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	labels := []string{}
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			labels = append(labels, control.Label)
		}
	}
	if !slices.Contains(labels, "전역") || !slices.Contains(labels, "alpha · 0") {
		t.Fatalf("the scope labels are %q, want 전역 and alpha · 0", labels)
	}
}

// The project scope marks an overridden setting with the project value badge and a reset core.settings-tab.reset titled by its label; the common scope
// marks it with the warn chip <project>: <value> (docs/spec/settings.md#scope-of-a-control).
func TestAnOverrideIsMarkedWithTheProjectBadgeAndTheTitledReset(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"top": true}, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	var badge, reset bool
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.override" && control.Label == "alpha 값" {
			badge = true
		}
		if control.Name == "core.settings-tab.reset" && strings.HasSuffix(control.Label, " 전역 값으로 되돌리기") {
			reset = true
		}
	}
	if !badge || !reset {
		t.Fatalf("the project tab has no badge alpha 값 (%v) or no titled reset (%v)", badge, reset)
	}
	f.run("core.settings-tab.scope", map[string]any{"scope": "common"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.applied" && strings.HasPrefix(control.Label, "alpha: ") {
			return
		}
	}
	t.Fatal("the common tab has no warn chip alpha: <value> of the override")
}

// The scope control shows only while a project is selected; without a project the page shows no scope control
// (docs/spec/settings.md#page-head).
func TestTheScopeControlIsAbsentOnTheProjectHome(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			t.Fatalf("the project home shows the scope control %q", control.Label)
		}
	}
}

// The page Installed shows neither the global badge core.settings-tab.badge nor a scope control: a page without settings shows neither
// (docs/spec/settings.md#page-head).
func TestTheInstalledPageShowsNoGlobalBadge(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.badge" && control.Label == "전역 전용" {
			t.Fatal("the installed page shows the badge 전역 전용")
		}
	}
}

// The menu badge of Installed carries its count as its title: the problem title or the update title with <n> (docs/spec/settings.md#menu).
func TestTheInstalledMenuBadgeCarriesItsTitle(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0", "1.2.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.nav" && control.Key != nil && *control.Key == "nav:installed" {
			if control.Badge != "1" || control.Title != "업데이트 1" {
				t.Fatalf("the Installed badge is %q with title %q, want 1 with 업데이트 1", control.Badge, control.Title)
			}
			return
		}
	}
	t.Fatal("no Installed menu item")
}

// Without a problem or an update, the menu item of Installed shows the folder count of the plugin state, which counts the plugin
// folders of plugins/ and not the installed rows (docs/spec/settings.md#menu).
func TestTheInstalledMenuCountIsTheFolderCount(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0"}}), folders: 2,
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.nav" && control.Key != nil && *control.Key == "nav:installed" {
			if control.Badge != "2" || control.Title != "" {
				t.Fatalf("the Installed count is %q with title %q, want the folder count 2 without a title", control.Badge, control.Title)
			}
			return
		}
	}
	t.Fatal("no Installed menu item")
}

// The page agents is global: it shows the global badge core.settings-tab.badge in place of the scope control, also while a project is selected
// (docs/spec/settings.md#agents).
func TestTheAgentsPageShowsTheGlobalBadgeWhileAProjectIsSelected(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	badge := false
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			t.Fatalf("the agents page shows the scope control %q", control.Label)
		}
		if control.Name == "core.settings-tab.badge" && control.Label == "전역 전용" {
			badge = true
		}
	}
	if !badge {
		t.Fatal("the agents page shows no badge 전역 전용")
	}
}

// The titled reset of an override runs core.settings.reset with its key and the project scope, the form of the command that
// docs/spec/settings.md#scope-of-a-control states as {keys, scope}.
func TestTheTitledResetOfAnOverrideRunsTheProjectScope(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"top": true}, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	for _, control := range f.modal().Controls {
		if control.Name != "core.settings-tab.reset" || !strings.HasSuffix(control.Label, " 전역 값으로 되돌리기") {
			continue
		}
		if control.Command == nil {
			t.Fatalf("the titled reset %q has no command", control.Label)
		}
		if got := control.Command.Params["scope"]; got != "project" {
			t.Fatalf("the titled reset %q runs %s with scope %v, want project", control.Label, control.Command.Name, got)
		}
		return
	}
	t.Fatalf("the project tab has no titled reset")
}

// The one reset button of the workspace list resets every key of the list that the project overrides: the side switches, the
// side links and sidebarOrder, as packages/workbench/settings-sides.js does (docs/spec/settings.md#scope-of-a-control).
func TestTheWorkspaceResetCountsAnOverriddenSideSwitch(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"top": true}, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	for _, control := range f.modal().Controls {
		if control.Name != "core.settings-tab.reset" || control.Label != "alpha 값 지우기" {
			continue
		}
		keys, _ := control.Command.Params["keys"].([]any)
		for _, key := range keys {
			if key == "top" {
				return
			}
		}
		t.Fatalf("the workspace reset %q has keys %v, want top among them", control.Label, keys)
	}
	t.Fatalf("the workspace list has no reset alpha 값 지우기 for an overridden side switch")
}

// The head of a search result shows the scope segment with the project when a result is a setting that a project can override, and
// the global badge Global only otherwise (docs/spec/settings.md#search).
func TestTheFindOfAGlobalSettingShowsTheGlobalBadge(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.find", map[string]any{"query": "memorySaver"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.badge" && control.Label == "전역 전용" {
			return
		}
	}
	t.Fatalf("the search result of a global setting has no badge 전역 전용, texts %q", f.tester.Texts())
}

func TestTheFindOfAProjectSettingShowsTheProjectScope(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.find", map[string]any{"query": "gap"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			return
		}
	}
	t.Fatalf("the search result of a project setting has no scope segment, texts %q", f.tester.Texts())
}

// A menu badge with a tone is the Badge of the component set, the element core.settings-tab.badge of badge-h (20) high, as web draws
// the update count of Installed (docs/spec/settings.md#menu).
func TestTheInstalledMenuBadgeIsTheBadgeComponent(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0", "1.2.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	badge, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.badge", "")
	if !ok {
		t.Fatalf("the menu draws its update count as no Badge, texts %q", f.tester.Texts())
	}
	if badge.Bounds.H != 20 {
		t.Errorf("the menu badge is %v high, want badge-h (20)", badge.Bounds.H)
	}
}
