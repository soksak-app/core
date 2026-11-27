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

// The scope segment names the project and counts its overrides: 전역 | <project> · <n> (docs/spec/settings.md#page-head).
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

// The project scope marks an overridden setting with the badge <project> 값 and a reset titled <label> 전역 값으로 되돌리기; the common scope
// marks it with the warn chip <project>: <value> (docs/spec/settings.md#scope-of-a-control).
func TestAnOverrideIsMarkedWithTheProjectBadgeAndTheTitledReset(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "mode", "value": "dark", "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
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
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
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

// The page Installed shows neither the badge 전역 전용 nor a scope control: a page without settings shows neither
// (docs/spec/settings.md#page-head).
func TestTheInstalledPageShowsNoCommonOnlyBadge(t *testing.T) {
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

// The menu badge of Installed carries its count as its title: 문제 <n> or 업데이트 <n> (docs/spec/settings.md#menu).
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

// The page 에이전트 연동 is common only: it shows the badge 전역 전용 in place of the scope control, also while a project is selected
// (docs/spec/settings.md#agents).
func TestTheAgentsPageShowsTheCommonOnlyBadgeWhileAProjectIsSelected(t *testing.T) {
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

// The reset control of an override runs the reset in the project scope, which removes the project value
// (docs/spec/settings.md#scope-of-a-control).
func TestTheResetOfAnOverrideRunsInTheProjectScope(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "mode", "value": "dark", "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.reset" && control.Key != nil && *control.Key == "reset:mode" {
			if control.Command == nil || control.Command.Name != "core.settings.reset" || control.Command.Params["scope"] != "project" {
				t.Fatalf("the reset of mode runs %+v, want core.settings.reset with the scope project", control.Command)
			}
			return
		}
	}
	t.Fatal("the project tab has no reset control for mode")
}

// The scope segment of a search names the project only when a result is a setting that the project overrides; a result that no
// project overrides shows the badge 전역 전용 and no scope segment (docs/spec/settings.md#search).
func TestTheSearchResultsNameTheScopeOfTheirSettings(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "mode", "value": "dark", "scope": "project"})
	f.run("core.settings-tab.find", map[string]any{"query": "mode"})
	named, labels := false, []string{}
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			labels = append(labels, control.Label)
			named = named || control.Label == "alpha · 1"
		}
	}
	if !named {
		t.Fatalf("the scope labels of the results of mode are %q, want alpha · 1", labels)
	}
	f.run("core.settings-tab.find", map[string]any{"query": "memorySaver"})
	scopes, badge := 0, false
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.scope" {
			scopes++
		}
		if control.Name == "core.settings-tab.badge" && control.Label == "전역 전용" {
			badge = true
		}
	}
	if scopes != 0 || !badge {
		t.Fatalf("the results of memorySaver show %d scope controls and the badge 전역 전용 (%v), want none and the badge", scopes, badge)
	}
}

// The badge of an override and the chip of an applied project value carry their tones in the status: the project badge is acc and
// the common chip is warn (docs/spec/settings.md#scope-of-a-control).
func TestTheOverrideBadgeAndChipCarryTheirTones(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "mode", "value": "dark", "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "common"})
	chip := false
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.applied" && control.Key != nil && *control.Key == "applied:mode" {
			chip = control.Tone == "warn"
		}
	}
	if !chip {
		t.Fatal("the common chip of mode has no tone warn")
	}
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	badge := false
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.override" && control.Key != nil && *control.Key == "mode" {
			badge = control.Tone == "acc"
		}
	}
	if !badge {
		t.Fatal("the project badge of mode has no tone acc")
	}
}

// The caption under the workspace list resets everything the project overrides in one press: the switch of an overridden side, the
// links and the order (docs/spec/settings.md#order-rows).
func TestTheWorkspaceCaptionResetsItsOverridesInOnePress(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "sidebarOrder", "value": []string{"top", "left", "right", "bottom"}, "scope": "project"})
	f.run("core.settings.change", map[string]any{"key": "top", "value": true, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	var caption bool
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.reset" && control.Key != nil && *control.Key == "reset:sidebarOrder" {
			caption = control.Label == "alpha 값 지우기" && control.Command != nil && control.Command.Name == "core.settings.reset"
			keys, _ := control.Command.Params["keys"].([]any)
			if len(keys) != 2 || keys[0] != "top" || keys[1] != "sidebarOrder" || control.Command.Params["scope"] != "project" {
				t.Fatalf("the caption resets %v, want top and sidebarOrder in the project scope", keys)
			}
		}
	}
	if !caption {
		t.Fatal("the workspace caption alpha 값 지우기 is missing")
	}
	f.run("core.settings.reset", map[string]any{"keys": []string{"top", "sidebarOrder"}, "scope": "project"})
	if got := f.modal().keys("core.settings-tab.reset"); len(got) != 0 {
		t.Fatalf("after the caption the reset marks are %q", got)
	}
}

// The row of an overridden side shows the badge <project> 값 and no reset of its switch (docs/spec/settings.md#order-rows).
func TestAnOverriddenSideShowsItsProjectBadgeWithoutAReset(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.change", map[string]any{"key": "top", "value": true, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	badge := false
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.override" && control.Key != nil && *control.Key == "override:top" && control.Label == "alpha 값" {
			badge = true
		}
		if control.Name == "core.settings-tab.reset" && control.Key != nil && *control.Key == "reset:top" {
			t.Fatal("the overridden switch of top shows a reset in its row")
		}
	}
	if !badge {
		t.Fatal("the row of top has no badge alpha 값")
	}
}

// A reset applies its keys as one change and validates the effective values that result, so a reset that leaves a link without its
// set is refused with the error that names the set, and nothing is stored (docs/spec/settings.md#dependency-and-validation-rules).
func TestAResetThatLeavesALinkWithoutItsSetIsRefusedWithNothingChanged(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings.change", map[string]any{"key": "top", "value": false, "scope": "project"})
	sets := []any{map[string]any{"id": "set-p", "title": "프로젝트", "sections": []any{"acme.files"}, "layout": "list"}}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sets": sets, "links": []any{map[string]any{"place": "left", "plugin": nil, "set": "set-p"}}}, "scope": "project"})
	before := f.settingsStatus()
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{"links"}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "a left link requires a known set") {
		t.Fatalf("the reset of links answered %v, want the refusal that names the link and its set", err)
	}
	after := f.settingsStatus()
	if !slices.Equal(after.Overridden, before.Overridden) {
		t.Fatalf("the refused reset changed the overrides from %v to %v", before.Overridden, after.Overridden)
	}
}

// The caption sends the keys of every override of its list as one reset, so the refusal of a reset that leaves a link without its set
// holds for the caption too: the error names the set and no override changes (docs/spec/settings.md#dependency-and-validation-rules).
func TestTheCaptionKeysAreRefusedAsOneResetWhenALinkLosesItsSet(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings.change", map[string]any{"key": "top", "value": false, "scope": "project"})
	f.run("core.settings.change", map[string]any{"key": "sidebarOrder", "value": []string{"top", "left", "right", "bottom"}, "scope": "project"})
	sets := []any{map[string]any{"id": "set-p", "title": "프로젝트", "sections": []any{"acme.files"}, "layout": "list"}}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sets": sets, "links": []any{map[string]any{"place": "left", "plugin": nil, "set": "set-p"}}}, "scope": "project"})
	before := f.settingsStatus()
	err := f.finish("core.settings.reset", map[string]any{"keys": []string{"top", "links", "sidebarOrder"}, "scope": "project"})
	if err == nil || !strings.Contains(err.Error(), "a left link requires a known set: ") {
		t.Fatalf("the caption reset answered %v, want the refusal that names the set", err)
	}
	after := f.settingsStatus()
	if !slices.Equal(after.Overridden, before.Overridden) {
		t.Fatalf("the refused caption reset changed the overrides from %v to %v", before.Overridden, after.Overridden)
	}
}

// A reset of the links clears them when the project does not override the sets, because the link then names a set that the common
// sets still hold (docs/spec/settings.md#dependency-and-validation-rules).
func TestAResetOfLinksClearsThemWhenTheSetsAreNotOverridden(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	common := []any{map[string]any{"id": "set-c", "title": "전역", "sections": []any{"acme.files"}, "layout": "list"}}
	// The common sets replace the defaults, so the common links name the new set as well.
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sets": common, "links": []any{map[string]any{"place": "left", "plugin": nil, "set": "set-c"}}}, "scope": "common"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"links": []any{map[string]any{"place": "right", "plugin": nil, "set": "set-c"}}}, "scope": "project"})
	if !slices.Contains(f.settingsStatus().Overridden, "links") {
		t.Fatal("the project does not override the links before the reset")
	}
	f.run("core.settings.reset", map[string]any{"keys": []string{"links"}, "scope": "project"})
	if slices.Contains(f.settingsStatus().Overridden, "links") {
		t.Fatal("the reset of the links left the project links in place")
	}
}
