package workbench_test

import (
	"strings"
	"testing"
)

// badgeDocument is the installed document whose plugin textprobe declares the status textprobe.state and a Badge of it on its settings
// page.
func badgeDocument(t *testing.T) string {
	t.Helper()
	document := strings.Replace(installedDocument, `"status": [{"name": "textprobe.screen",`,
		`"status": [{"name": "textprobe.state", "description": "the state", "schema": {"type": "array"}}, {"name": "textprobe.screen",`, 1)
	document = strings.Replace(document, `"items":[{"component":"Segmented","label":"모양"`, `"items":[{"component":"Badge","label":"상태","source":"textprobe.state"},{"component":"Segmented","label":"모양"`, 1)
	if strings.Count(document, "textprobe.state") != 2 {
		t.Fatal("the test document declares no Badge of textprobe.state")
	}
	return document
}

// watchState makes the surface of textprobe register textprobe.state and answers the watch of the settings page.
func (r *viewRelay) watchState(surface string) {
	r.t.Helper()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.state"}})
	var watch map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		for _, each := range r.pushed {
			if data, ok := each["data"].(map[string]any); ok && data["method"] == "status.watch" {
				if params, _ := data["params"].(map[string]any); params["name"] == "textprobe.state" {
					watch = data
				}
			}
		}
		return watch != nil
	})
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": watch["id"]}})
}

// stateChange is the payload of the view call that sends value as the first version of textprobe.state.
func stateChange(value any) map[string]any {
	return map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state", "value": value, "version": 1}}
}

// A Badge of a plugin page draws one badge of each {label, tone} of the status that its source names, as the surface of the plugin sends
// it while the page is shown; before a value arrives it draws no badge and refuses nothing, and another page ends the observation
// (docs/spec/settings.md#declarations).
func TestABadgeOfAPluginPageDrawsTheSentStatus(t *testing.T) {
	r := newViewRelayWith(t, &surfaceHost{}, badgeDocument(t))
	surface := r.surface()
	r.f.run("core.settings.open", nil)
	r.f.run("core.settings-tab.plugin", map[string]any{"plugin": "textprobe"})
	r.f.settle()
	if !r.f.tester.HasText("모양") {
		t.Fatalf("the page of textprobe is not drawn: %q", r.f.tester.Texts())
	}
	if r.f.has("core.settings-tab.badge", "연결됨") {
		t.Fatal("the Badge draws a badge before the status has a value")
	}
	r.watchState(surface)
	r.call(surface, "runtime.native.call", stateChange([]any{map[string]any{"label": "연결됨", "tone": "ok"}, map[string]any{"label": "느림", "tone": "warn"}, map[string]any{"label": "끊김", "tone": "err"}}))
	r.f.settle()
	// A Badge takes the five tones of every Badge, err among them (docs/spec/settings.md#special-components).
	for _, control := range []struct{ label, tone string }{{"연결됨", "ok"}, {"느림", "warn"}, {"끊김", "err"}} {
		found := false
		for _, each := range r.f.modal().Controls {
			if each.Name == "core.settings-tab.badge" && each.Label == control.label {
				found = true
			}
		}
		if !found {
			t.Errorf("the Badge draws no badge %s: %q", control.label, r.f.tester.Texts())
		}
	}
	// Another page ends the observation of the status, which the surface receives as the end of the watch.
	r.f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		for _, each := range r.pushed {
			if data, ok := each["data"].(map[string]any); ok && data["method"] == "status.unwatch" {
				if params, _ := data["params"].(map[string]any); params["name"] == "textprobe.state" {
					return true
				}
			}
		}
		return false
	})
}

// A value outside the form of a Badge shows its error through the error display path and draws no badge, and the next value of the form
// withdraws the error (docs/spec/settings.md#declarations).
func TestABadgeRefusesAValueOutsideItsForm(t *testing.T) {
	r := newViewRelayWith(t, &surfaceHost{}, badgeDocument(t))
	surface := r.surface()
	r.f.run("core.settings.open", nil)
	r.f.run("core.settings-tab.plugin", map[string]any{"plugin": "textprobe"})
	r.f.settle()
	r.watchState(surface)
	records := viewCallShowing(t, r.f, r.stored, surface, "runtime.native.call", stateChange([]any{map[string]any{"label": "깨짐", "tone": "red"}}))
	want := `plugin textprobe status textprobe.state: the Badge reads [{label, tone}] with a tone of ok, warn, err, acc or neutral, it has [{"label":"깨짐","tone":"red"}]`
	found := false
	for _, record := range records {
		if strings.Contains(record.text, want) {
			found = true
		}
	}
	if !found {
		t.Fatalf("no shown error %q in %+v", want, records)
	}
	for _, each := range r.f.modal().Controls {
		if each.Name == "core.settings-tab.badge" && each.Label == "깨짐" {
			t.Fatal("the Badge draws the value outside its form")
		}
	}
	// A value of the form withdraws the error and draws its badges.
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state",
		"value": []any{map[string]any{"label": "연결됨", "tone": "ok"}}, "version": 2}})
	r.f.settle()
	for _, text := range r.f.tester.Texts() {
		if strings.Contains(text, "status textprobe.state: the Badge") {
			t.Fatalf("the error of the value outside the form stays shown: %s", text)
		}
	}
	if !r.f.has("core.settings-tab.badge", "연결됨") {
		t.Fatalf("the value of the form draws no badge: %q", r.f.tester.Texts())
	}
}
