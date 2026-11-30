package workbench_test

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A row of Installed shows the refused badge for a refused plugin, and not the requires badge, which the state requires
// shows (docs/spec/settings.md#plugins).
func TestARefusedPluginRowShowsTheRefusedBadgeOnly(t *testing.T) {
	record := func() map[string]any {
		return map[string]any{"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}
	}
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"alpha": {"1.0.0"}, "beta": {"1.0.0"}}),
		plugins: map[string]map[string]any{"alpha": record(), "beta": record()}}
	plugins.core = "1.0.0"
	stored := &storedHost{plugins: plugins, installed: `{"plugins":[
		{"id":"alpha","package":"@scope/plugin-alpha","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"alpha","name":"알파","description":"alpha","contributes":{}}},
		{"id":"beta","package":"@scope/plugin-beta","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"beta","name":"베타","description":"beta","contributes":{},"state":{}}}]}`}
	f := startedShell(t, stored)
	f.pending.drain(t)
	f.tester.Frame()
	f.pending.drain(t)
	// The refused manifest records its error, which settle reports as a failure, so the page is opened without settle.
	for _, command := range []struct {
		name   string
		params any
	}{{"core.settings.open", nil}, {"core.settings-tab.nav", map[string]string{"page": "installed"}}} {
		raw, err := json.Marshal(command.params)
		if err != nil {
			t.Fatal(err)
		}
		f.shell.Registry().RunLater(command.name, raw, func(_ any, err error) {
			if err != nil {
				t.Fatal(err)
			}
		})
		f.pending.drain(t)
		f.tester.Frame()
	}
	badges := labelsOf(f.controlsOf(), "core.settings-tab.badge")
	if !slices.Contains(badges, "불러오지 못함") || slices.Contains(badges, "필요한 플러그인 없음") {
		t.Fatalf("the badges of the refused plugin are %q", badges)
	}
}

// A row of Installed shows the development build badge for an installed version newer than the newest published version
// (docs/spec/settings.md#plugins).
func TestAnInstalledVersionNewerThanThePublishedOneShowsTheDevelopmentBuildBadge(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0", "1.2.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "2.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	if badges := labelsOf(f.controlsOf(), "core.settings-tab.badge"); !slices.Contains(badges, "개발 빌드") {
		t.Fatalf("the badges are %q, want 개발 빌드", badges)
	}
}

// A row of Installed shows the requires badge for an enabled plugin whose required category no loaded plugin serves, and not
// the reload badge (docs/spec/settings.md#plugins).
func TestAPluginThatRequiresAMissingCategoryShowsTheRequiresBadge(t *testing.T) {
	f := categoryShell(t, enabledPlugins("boxprobe", "textprobe"), categoryDocument)
	if err := f.runQuiet("core.settings.open", nil); err != nil {
		t.Fatal(err)
	}
	if err := f.runQuiet("core.settings-tab.nav", map[string]string{"page": "installed"}); err != nil {
		t.Fatal(err)
	}
	badges := labelsOf(f.controlsOf(), "core.settings-tab.badge")
	if !slices.Contains(badges, "필요한 플러그인 없음") || slices.Contains(badges, "창을 다시 불러오면 적용") {
		t.Fatalf("the badges of the plugin that requires a missing category are %q", badges)
	}
}

// A row of Installed shows the reload badge for an enabled plugin that the window did not load, which the next window
// loads (docs/spec/settings.md#plugins).
func TestAnEnabledPluginThatTheWindowDidNotLoadShowsTheReloadBadge(t *testing.T) {
	f := categoryShell(t, enabledPlugins("boxprobe", "gamma"), categoryDocument)
	if err := f.runQuiet("core.settings.open", nil); err != nil {
		t.Fatal(err)
	}
	if err := f.runQuiet("core.settings-tab.nav", map[string]string{"page": "installed"}); err != nil {
		t.Fatal(err)
	}
	badges := labelsOf(f.controlsOf(), "core.settings-tab.badge")
	if !slices.Contains(badges, "창을 다시 불러오면 적용") || slices.Contains(badges, "필요한 플러그인 없음") {
		t.Fatalf("the badges of the enabled plugin that the window did not load are %q", badges)
	}
}

// The meta line of the Use row of a plugin ends with its contributions, each as <point> <n> · <state label> (docs/spec/settings.md#plugin-page).
func TestTheUseRowMetaEndsWithTheContributionOfThePlugin(t *testing.T) {
	record := map[string]any{"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"alpha": {"1.0.0"}}),
		plugins: map[string]map[string]any{"alpha": record}}
	plugins.core = "1.0.0"
	stored := &storedHost{plugins: plugins, installed: `{"plugins":[
		{"id":"alpha","package":"@scope/plugin-alpha","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"alpha","name":"알파","description":"alpha","contributes":{"probe.list":[{"range":"^1.0.0","module":"ui/a.js","label":"first"}]}}}]}`}
	f := startedShell(t, stored)
	f.pending.drain(t)
	f.tester.Frame()
	f.pending.drain(t)
	for _, command := range []struct {
		name   string
		params any
	}{{"core.settings.open", nil}, {"core.settings-tab.plugin", map[string]string{"plugin": "alpha"}}} {
		raw, err := json.Marshal(command.params)
		if err != nil {
			t.Fatal(err)
		}
		f.shell.Registry().RunLater(command.name, raw, func(_ any, err error) {
			if err != nil {
				t.Fatal(err)
			}
		})
		f.pending.drain(t)
		f.tester.Frame()
	}
	for _, text := range f.tester.Texts() {
		if strings.Contains(text, "설치 1.0.0") && strings.HasSuffix(text, "probe.list 1 · 제공자 없음") {
			return
		}
	}
	t.Fatalf("the Use row meta line does not end with the contribution probe.list 1 · 제공자 없음, texts %q", f.tester.Texts())
}

// The info button at the end of a row of Installed is the small ghost icon-only Button with the design icon settings-right: a square of
// button-sm-h inside the pane, as the page draws it (docs/spec/settings.md#plugins).
func TestTheInfoButtonOfAnInstalledRowIsTheSmallIconButton(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	side, _ := declared.Metric("button-sm-h")
	info := f.box("core.settings-tab.plugin", "plugin:card")
	pane := f.box("core.settings-tab.pane", "")
	if float64(info.W) != side || float64(info.H) != side || info.X+info.W > pane.X+pane.W {
		t.Fatalf("the info button is %+v in the pane %+v, want a square of button-sm-h %v inside the pane", info, pane, side)
	}
}
