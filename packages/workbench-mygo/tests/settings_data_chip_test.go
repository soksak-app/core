package workbench_test

import (
	"reflect"
	"strings"
	"testing"
)

// chipDocument is the installed document whose plugin textprobe declares the status textprobe.state and a removable Chip of it on its
// settings page, whose × runs textprobe.drop.
func chipDocument(t *testing.T) string {
	t.Helper()
	document := strings.Replace(installedDocument, `"status": [{"name": "textprobe.screen",`,
		`"status": [{"name": "textprobe.state", "description": "the state", "schema": {"type": "array"}}, {"name": "textprobe.screen",`, 1)
	document = strings.Replace(document, `"items":[{"component":"Segmented","label":"모양"`,
		`"items":[{"component":"Chip","label":"폴더","source":"textprobe.state","remove":true,"command":"textprobe.drop"},{"component":"Segmented","label":"모양"`, 1)
	if strings.Count(document, "textprobe.state") != 2 {
		t.Fatal("the test document declares no Chip of textprobe.state")
	}
	return document
}

// openChipPage opens the settings page of textprobe with its Chip and answers the watch of textprobe.state.
func openChipPage(t *testing.T) (*viewRelay, string) {
	t.Helper()
	r := newViewRelayWith(t, &surfaceHost{}, chipDocument(t))
	surface := r.surface()
	r.f.run("core.settings.open", nil)
	r.f.run("core.settings-tab.plugin", map[string]any{"plugin": "textprobe"})
	r.f.settle()
	if !r.f.tester.HasText("모양") {
		t.Fatalf("the page of textprobe is not drawn: %q", r.f.tester.Texts())
	}
	r.watchState(surface)
	return r, surface
}

// A Chip with source draws one chip of each {value, label} of the status that its source names, keyed by the value, a text or a number;
// before a value arrives it draws no chip (docs/spec/settings.md#declarations).
func TestAChipWithSourceDrawsTheSentValues(t *testing.T) {
	r, surface := openChipPage(t)
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.value-chip", "src"); ok {
		t.Fatal("the Chip draws a chip before the status has a value")
	}
	r.call(surface, "runtime.native.call", stateChange([]any{map[string]any{"value": "src", "label": "소스"}, map[string]any{"value": 7, "label": "일곱"}}))
	r.f.settle()
	for _, want := range []struct{ key, label string }{{"src", "소스"}, {"7", "일곱"}} {
		if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.value-chip", want.key); !ok {
			t.Errorf("no chip %s: %q", want.key, r.f.tester.Texts())
		}
		if !r.f.tester.HasText(want.label) {
			t.Errorf("the chip %s does not show %s: %q", want.key, want.label, r.f.tester.Texts())
		}
	}
}

// The × of a removable Chip with source runs the item command with the value of its chip as it was sent (docs/spec/settings.md#controls).
func TestTheRemoveOfAChipWithSourceRunsItsCommandWithTheValue(t *testing.T) {
	r, surface := openChipPage(t)
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.drop"})
	r.call(surface, "runtime.native.call", stateChange([]any{map[string]any{"value": 7, "label": "일곱"}}))
	r.f.settle()
	r.f.click("core.settings-tab.row-act", "7")
	request := r.request(0)
	if request["command"] != "textprobe.drop" || !reflect.DeepEqual(request["params"], map[string]any{"value": float64(7)}) {
		t.Fatalf("× sent %v", request)
	}
}

// A value outside the form of a Chip shows its error through the error display path and draws no chip, and the next value of the form
// withdraws the error (docs/spec/settings.md#declarations).
func TestAChipRefusesAValueOutsideItsForm(t *testing.T) {
	r, surface := openChipPage(t)
	for index, bad := range []struct {
		value any
		text  string
	}{
		{[]any{map[string]any{"value": true, "label": "참"}}, `[{"label":"참","value":true}]`},
		{[]any{map[string]any{"value": "src"}}, `[{"value":"src"}]`},
	} {
		version := 2*index + 1
		records := viewCallShowing(t, r.f, r.stored, surface, "runtime.native.call", map[string]any{"name": "changed",
			"payload": map[string]any{"name": "textprobe.state", "value": bad.value, "version": version}})
		want := `plugin textprobe status textprobe.state: the Chip reads [{value, label}] with a text or number value and a text label, it has ` + bad.text
		found := false
		for _, record := range records {
			if strings.Contains(record.text, want) {
				found = true
			}
		}
		if !found {
			t.Fatalf("no shown error %q in %+v", want, records)
		}
		if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.value-chip", "src"); ok {
			t.Fatal("the Chip draws the value outside its form")
		}
		r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state", "value": nil, "version": version + 1}})
		r.f.settle()
	}
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state",
		"value": []any{map[string]any{"value": "src", "label": "소스"}}, "version": 5}})
	r.f.settle()
	for _, text := range r.f.tester.Texts() {
		if strings.Contains(text, "status textprobe.state: the Chip") {
			t.Fatalf("the error of the value outside the form stays shown: %s", text)
		}
	}
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.value-chip", "src"); !ok {
		t.Fatalf("the value of the form draws no chip: %q", r.f.tester.Texts())
	}
}
