// The application update of a window: the status core.app, its commands, and what the plugin page shows of it.
package workbench_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"slices"
	"strings"
	"testing"
)

const appRelease = "https://github.com/soksak-app/core/releases/download/v2.0.0/soksak-2.0.0-darwin-arm64.zip"

type updateStatus struct {
	Version   *string
	Available *struct {
		Version string
		Release *string
	}
	Operation *struct {
		State, Version string
		Error          *string
	}
	Error        *string
	Incompatible []struct {
		ID, Installed, Range string
		Compatible           *string
	}
}

func listed(version, engine string) map[string]any {
	return map[string]any{"version": version, "engines": map[string]string{"soksak": engine}, "sidecars": map[string]string{}}
}

// updateShell is a window whose host lists core 2.0.0, shown on the plugin page.
func updateShell(t *testing.T, candidate string) (*shellFixture, *storedHost) {
	t.Helper()
	record := func(version string) map[string]any {
		return map[string]any{"version": version, "enabled": true, "sidecars": map[string]string{}}
	}
	plugins := &pluginsHost{core: "1.0.0", registry: "file:///index.json", plugins: map[string]map[string]any{
		"beta": record("1.0.0"), "alpha": record("1.0.0"), "gamma": record("9.9.9"), "delta": record("1.0.0")},
		index: map[string]any{"format": 1, "sidecars": []any{}, "packs": []any{}, "plugins": []any{
			map[string]any{"id": "alpha", "name": "alpha", "description": "a", "versions": []any{listed("1.0.0", "^1.0.0"), listed("1.1.0", "^2.0.0"), listed("1.2.0", "^2.0.0"), listed("1.3.0", "^2.0.0")}},
			map[string]any{"id": "beta", "name": "beta", "description": "b", "versions": []any{listed("1.0.0", "^1.0.0")}},
			map[string]any{"id": "gamma", "name": "gamma", "description": "c", "versions": []any{listed("1.0.0", "^1.0.0")}},
			map[string]any{"id": "delta", "name": "delta", "description": "d", "versions": []any{listed("1.0.0", ">=1.0.0")}}},
			"revoked": map[string]any{"sidecars": []any{}, "plugins": []any{map[string]any{"id": "alpha", "version": "1.3.0", "reason": "broken"}}}}}
	stored := &storedHost{plugins: plugins, appUpdate: map[string]any{"version": "1.0.0", "available": nil}}
	if candidate != "" {
		stored.appUpdate = map[string]any{"version": "1.0.0", "available": map[string]any{"version": "2.0.0",
			"release": map[string]string{"url": candidate, "sha256": strings.Repeat("0", 64)}}}
	}
	f := newShell(t, stored)
	f.settle()
	return f, stored
}

func (f *shellFixture) appUpdateStatus() updateStatus {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.app")
	if err != nil {
		f.t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	var status updateStatus
	if err := json.Unmarshal(encoded, &status); err != nil {
		f.t.Fatal(err)
	}
	return status
}

func TestCoreAppReportsTheCandidateAndThePluginsThatDoNotFitIt(t *testing.T) {
	f, _ := updateShell(t, appRelease)
	openInstalled(t, f)
	status := f.appUpdateStatus()
	if status.Version == nil || *status.Version != "1.0.0" || status.Available == nil || status.Available.Version != "2.0.0" {
		t.Fatalf("the status is %+v", status)
	}
	if page := "https://github.com/soksak-app/core/releases/tag/v2.0.0"; status.Available.Release == nil || *status.Available.Release != page {
		t.Fatalf("the release page is %v", status.Available.Release)
	}
	if status.Operation != nil || status.Error != nil {
		t.Fatalf("the status is %+v", status)
	}
	var got []string
	for _, item := range status.Incompatible {
		line := item.ID + " " + item.Installed + " " + item.Range + " "
		if item.Compatible != nil {
			line += *item.Compatible
		}
		got = append(got, line)
	}
	if want := []string{"alpha 1.0.0 ^1.0.0 1.2.0", "beta 1.0.0 ^1.0.0 "}; !reflect.DeepEqual(got, want) {
		t.Fatalf("the incompatible plugins are %q, want %q", got, want)
	}
	if _, ok := findControl(f.controlsOf(), "core.settings-tab.plugins.app", "core"); !ok {
		t.Fatalf("the installed page shows no core row: %+v", f.controlsOf())
	}
}

// The title bar holds only the window tools of its screen, so no update control is drawn in it (docs/spec/external-sidebars.md#window-tools).
func TestTheTitleBarHasNoUpdateControl(t *testing.T) {
	f, _ := updateShell(t, appRelease)
	if f.tester.HasText(fmt.Sprintf("업데이트 %d", len(f.pluginStatus().Updates)+1)) {
		t.Fatalf("the title bar shows the update count: %q", f.tester.Texts())
	}
}

func TestARegistryURLThatIsNoReleaseHasNoReleasePage(t *testing.T) {
	f, stored := updateShell(t, "file:///releases/soksak-2.0.0.zip")
	openInstalled(t, f)
	if status := f.appUpdateStatus(); status.Available == nil || status.Available.Release != nil {
		t.Fatalf("the status is %+v", status)
	}
	if err := f.finish("core.app.release", struct{}{}); err == nil || err.Error() != "the application update has no release page" {
		t.Fatalf("the command answered %v", err)
	}
	if len(stored.opened) != 0 {
		t.Fatalf("the host opened %s", stored.opened)
	}
}

func TestCoreAppReleaseOpensTheReleasePage(t *testing.T) {
	f, stored := updateShell(t, appRelease)
	openInstalled(t, f)
	if err := f.finish("core.app.release", struct{}{}); err != nil {
		t.Fatal(err)
	}
	if len(stored.opened) != 1 || string(stored.opened[0]) != `{"url":"https://github.com/soksak-app/core/releases/tag/v2.0.0"}` {
		t.Fatalf("the host opened %s", stored.opened)
	}
}

func TestAFailedReadIsTheErrorOfCoreApp(t *testing.T) {
	f, stored := updateShell(t, appRelease)
	stored.failing = map[string]error{"appUpdateState": errors.New("the index is unreadable")}
	f.shell.Event("window-active", nil)
	f.settle()
	status := f.appUpdateStatus()
	if status.Error == nil || !strings.Contains(*status.Error, "the index is unreadable") || status.Version != nil || status.Available != nil {
		t.Fatalf("the status is %+v", status)
	}
	if len(status.Incompatible) != 0 {
		t.Fatalf("the status is %+v", status)
	}
}

func TestCoreAppUpdateStagesAndAppliesTheCandidate(t *testing.T) {
	f, stored := updateShell(t, appRelease)
	openInstalled(t, f)
	stored.calls = nil
	if err := f.finish("core.app.update", struct{}{}); err != nil {
		t.Fatal(err)
	}
	if want := []string{"appUpdateStage", "appUpdateApply"}; !reflect.DeepEqual(filterCalls(stored.calls, "appUpdate"), want) {
		t.Fatalf("the host calls are %v", stored.calls)
	}
	if status := f.appUpdateStatus(); status.Operation == nil || status.Operation.State != "applying" || status.Operation.Version != "2.0.0" {
		t.Fatalf("the status is %+v", status)
	}
}

func TestAFailedStageIsTheOperationOfCoreApp(t *testing.T) {
	f, stored := updateShell(t, appRelease)
	openInstalled(t, f)
	stored.failing = map[string]error{"appUpdateStage": errors.New("no space")}
	var failure error
	f.shell.Registry().RunLater("core.app.update", json.RawMessage(`{}`), func(_ any, err error) { failure = err })
	f.pending.drain(t)
	f.tester.Frame()
	f.pending.drain(t)
	f.tester.Frame()
	if failure == nil || !strings.Contains(failure.Error(), "no space") {
		t.Fatalf("the command answered %v", failure)
	}
	status := f.appUpdateStatus()
	if status.Operation == nil || status.Operation.State != "failed" || status.Operation.Error == nil || !strings.Contains(*status.Operation.Error, "no space") {
		t.Fatalf("the status is %+v", status)
	}
	// The failure is an error of the status, so it shows through the one display path of errors, the toast (docs/spec/notifications.md#toasts).
	f.runExpectingErrors("core.settings.open", nil)
	f.runExpectingErrors("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.tester.Frame()
	if f.noticeFor("2.0.0 업데이트하지 못했습니다: no space") == "" {
		t.Fatalf("the toasts are %+v", f.toasts())
	}
}

func TestCoreAppUpdateWithoutACandidateFails(t *testing.T) {
	f, stored := updateShell(t, "")
	stored.calls = nil
	if err := f.finish("core.app.update", struct{}{}); err == nil || err.Error() != "no application update is available" {
		t.Fatalf("the command answered %v", err)
	}
	if got := filterCalls(stored.calls, "appUpdateSt"); len(got) != 0 {
		t.Fatalf("the host calls are %v", got)
	}
}

// core.plugins.registry answers after the frame that shows the application update of the new index, as the page answers after
// appUpdate.refresh: a request that the caller sends after the answer finds the update control. The host answers the read of the
// application update after the frame of the plugin state, so the command cannot answer with that frame.
func TestTheRegistryCommandAnswersAfterTheFrameThatShowsTheApplicationUpdate(t *testing.T) {
	f, stored := updateShell(t, "")
	stored.appUpdate = map[string]any{"version": "1.0.0", "available": map[string]any{"version": "2.0.0",
		"release": map[string]string{"url": appRelease, "sha256": strings.Repeat("0", 64)}}}
	hold := newGate()
	stored.holdAppUpdate = hold
	answered := false
	var found error
	f.shell.Registry().RunLater("core.plugins.registry", json.RawMessage(`{"index":"file:///index.json"}`), func(_ any, err error) {
		if err != nil {
			t.Errorf("core.plugins.registry failed: %v", err)
		}
		answered = true
		_, found = f.shell.Registry().Answer("element.rect", json.RawMessage(`{"name":"core.chrome.settings"}`), nil)
	})
	f.settle()
	if answered {
		t.Fatalf("core.plugins.registry answered before the host answered the read of the application update (request after it: %v)", found)
	}
	hold.open()
	f.settle()
	if !answered {
		t.Fatal("core.plugins.registry did not answer")
	}
	if found != nil {
		t.Fatalf("a request after the answer of core.plugins.registry failed: %v", found)
	}
}

// filterCalls returns the calls whose name starts with prefix.
func filterCalls(calls []string, prefix string) []string {
	var found []string
	for _, name := range calls {
		if strings.HasPrefix(name, prefix) {
			found = append(found, name)
		}
	}
	return found
}

// openInstalled shows the installed page, which reads the application update when it is shown (docs/spec/settings.md#plugins).
func openInstalled(t *testing.T, f *shellFixture) {
	t.Helper()
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
}

// The core update is a plugin row of Installed: its name is core, its meta line is core · v<running>, and its badge is the update badge with the available version
// (docs/spec/settings.md#installed).
func TestTheCoreUpdateIsAPluginRowWithItsMetaAndBadge(t *testing.T) {
	f, _ := updateShell(t, appRelease)
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	if !f.tester.HasText("core · v1.0.0") {
		t.Fatalf("the core row shows no meta line core · v1.0.0: %q", f.tester.Texts())
	}
	if badges := labelsOf(f.controlsOf(), "core.settings-tab.badge"); !slices.Contains(badges, "업데이트 2.0.0") {
		t.Fatalf("the core row shows the badges %q, want 업데이트 2.0.0", badges)
	}
	if f.tester.HasText("core: 1.0.0 → 2.0.0") {
		t.Fatal("the core row is still the caption core: 1.0.0 → 2.0.0")
	}
}

// Update all counts only the plugin rows with an update: the core update alone shows no button core.settings-tab.plugins.update-all (docs/spec/settings.md#installed).
func TestUpdateAllDoesNotCountTheCoreRow(t *testing.T) {
	f, _ := updateShell(t, appRelease)
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.settle()
	if f.tester.HasText("모두 업데이트 (1)") || f.tester.HasText("모두 업데이트") {
		t.Fatalf("the core update alone shows the button 모두 업데이트: %q", f.tester.Texts())
	}
}
