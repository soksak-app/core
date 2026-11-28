package workbench_test

import (
	"reflect"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// statusDocument is the installed document whose plugin textprobe declares the status textprobe.state and a Status of it on its settings
// page, whose first command is textprobe.drop.
func statusDocument(t *testing.T) string {
	t.Helper()
	document := strings.Replace(installedDocument, `"status": [{"name": "textprobe.screen",`,
		`"status": [{"name": "textprobe.state", "description": "the state", "schema": {"type": "array"}}, {"name": "textprobe.screen",`, 1)
	document = strings.Replace(document, `"items":[{"component":"Segmented","label":"모양"`,
		`"items":[{"component":"Status","label":"연결","source":"textprobe.state","commands":["textprobe.drop","textprobe.input"]},{"component":"Segmented","label":"모양"`, 1)
	if strings.Count(document, "textprobe.state") != 2 {
		t.Fatal("the test document declares no Status of textprobe.state")
	}
	return document
}

// statusRows is a value of textprobe.state with one row of each state.
var statusRows = []any{
	map[string]any{"id": "a", "label": "첫째", "path": "/one/a.json", "state": "ok"},
	map[string]any{"id": "b", "label": "둘째", "path": "/one/b.json", "state": "diff"},
	map[string]any{"id": "c", "label": "셋째", "path": "/one/c.json", "state": "missing"},
	map[string]any{"id": "d", "label": "넷째", "path": "/one/d.json", "state": "error"},
}

// openStatusPage opens the settings page of textprobe and sends value as textprobe.state.
func openStatusPage(t *testing.T) (*viewRelay, string) {
	t.Helper()
	r := newViewRelayWith(t, &surfaceHost{}, statusDocument(t))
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

// A Status of a plugin page draws one row of each {id, label, path, state} of its source: the element core.settings-tab.status-row keyed
// <source>:<id>, the badge of its state, its label over its path, and the button core.settings-tab.button while the state is not ok
// (docs/spec/settings.md#declarations).
func TestAStatusOfAPluginPageDrawsARowOfEachState(t *testing.T) {
	r, surface := openStatusPage(t)
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", "textprobe.state:a"); ok {
		t.Fatal("the Status draws a row before the status has a value")
	}
	r.call(surface, "runtime.native.call", stateChange(statusRows))
	r.f.settle()
	for _, want := range []struct{ id, label, path, badge string }{
		{"a", "첫째", "/one/a.json", "설치됨"}, {"b", "둘째", "/one/b.json", "다름"}, {"c", "셋째", "/one/c.json", "없음"}, {"d", "넷째", "/one/d.json", "오류"},
	} {
		key := "textprobe.state:" + want.id
		row, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", key)
		if !ok {
			t.Fatalf("no status row %s: %q", key, r.f.tester.Texts())
		}
		badge, hasBadge := nodeLabeled([]ui.ElementNode{row}, want.badge)
		label, hasLabel := nodeLabeled([]ui.ElementNode{row}, want.label)
		path, hasPath := nodeLabeled([]ui.ElementNode{row}, want.path)
		if !hasBadge || !hasLabel || !hasPath {
			t.Fatalf("the row %s lacks its badge %s, its label or its path: %+v", key, want.badge, row)
		}
		// The badge stands in the column of 78 points after the side padding of 10, and the label over the path follows the gap of 10.
		if label.Bounds.X != path.Bounds.X || label.Bounds.Y+label.Bounds.H > path.Bounds.Y {
			t.Errorf("the label %+v of %s does not stand over its path %+v", label.Bounds, key, path.Bounds)
		}
		if got := label.Bounds.X - row.Bounds.X; got != 10+78+10 {
			t.Errorf("the label of %s starts %.1f into its row, not after the badge column at 98", key, got)
		}
		if badge.Bounds.X-row.Bounds.X >= 10+78 {
			t.Errorf("the badge %+v of %s stands outside its column in the row %+v", badge.Bounds, key, row.Bounds)
		}
		_, fix := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.button", key)
		if fix != (want.id != "a") {
			t.Errorf("the row %s has the button 고치기 %v", key, fix)
		}
	}
}

// The button core.settings-tab.button of a Status row runs the first of the commands of the item with the id of its row (docs/spec/settings.md#declarations).
func TestTheFixButtonOfAStatusRowRunsTheFirstCommandWithItsID(t *testing.T) {
	r, surface := openStatusPage(t)
	for _, name := range []string{"textprobe.drop", "textprobe.input"} {
		r.call(surface, "runtime.command.register", map[string]any{"name": name})
	}
	r.call(surface, "runtime.native.call", stateChange(statusRows))
	r.f.settle()
	// The fourth row lies below the default window height of 800 points, so the test scrolls the settings pane until its button lies
	// inside the pane, as a person does (F1312-2).
	pane, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no pane of the settings tab")
	}
	button, _ := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.button", "textprobe.state:c")
	for i := 0; i < 10 && button.Bounds.Y+button.Bounds.H > pane.Bounds.Y+pane.Bounds.H; i++ {
		r.f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, 200)
		r.f.tester.Frame()
		button, _ = exposedNode(r.f.tester.ElementTree(), "core.settings-tab.button", "textprobe.state:c")
	}
	if button.Bounds.Y+button.Bounds.H > pane.Bounds.Y+pane.Bounds.H {
		t.Fatalf("the fix button at y %v stays below the pane, which ends at %v", button.Bounds.Y, pane.Bounds.Y+pane.Bounds.H)
	}
	r.f.click("core.settings-tab.button", "textprobe.state:c")
	request := r.request(0)
	if request["command"] != "textprobe.drop" || !reflect.DeepEqual(request["params"], map[string]any{"id": "c"}) {
		t.Fatalf("고치기 sent %v", request)
	}
}

// A value outside the form of a Status shows its error through the error display path and draws no row, and the next value of the form
// withdraws the error (docs/spec/settings.md#declarations).
func TestAStatusRefusesAValueOutsideItsForm(t *testing.T) {
	r, surface := openStatusPage(t)
	for index, bad := range []struct {
		value any
		text  string
	}{
		{[]any{map[string]any{"id": "a", "label": "첫째", "path": "/one/a.json", "state": "broken"}}, `[{"id":"a","label":"첫째","path":"/one/a.json","state":"broken"}]`},
		{[]any{map[string]any{"id": "a", "label": "첫째", "state": "ok"}}, `[{"id":"a","label":"첫째","state":"ok"}]`},
	} {
		version := 2*index + 1
		records := viewCallShowing(t, r.f, r.stored, surface, "runtime.native.call", map[string]any{"name": "changed",
			"payload": map[string]any{"name": "textprobe.state", "value": bad.value, "version": version}})
		want := `plugin textprobe status textprobe.state: the Status reads [{id, label, path, state}] of texts with a state of ok, diff, missing or error, it has ` + bad.text
		found := false
		for _, record := range records {
			if strings.Contains(record.text, want) {
				found = true
			}
		}
		if !found {
			t.Fatalf("no shown error %q in %+v", want, records)
		}
		if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", "textprobe.state:a"); ok {
			t.Fatal("the Status draws the value outside its form")
		}
		r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state", "value": nil, "version": version + 1}})
		r.f.settle()
	}
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state", "value": statusRows, "version": 5}})
	r.f.settle()
	for _, text := range r.f.tester.Texts() {
		if strings.Contains(text, "status textprobe.state: the Status") {
			t.Fatalf("the error of the value outside the form stays shown: %s", text)
		}
	}
	if _, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", "textprobe.state:a"); !ok {
		t.Fatalf("the value of the form draws no row: %q", r.f.tester.Texts())
	}
}

// listLabeled returns the list element with the label.
func listLabeled(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Role == ui.RoleList && node.Label == label {
			return node, true
		}
		if found, ok := listLabeled(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// A Status without rows draws its label and no list: the bordered box of the design holds rows, and an empty box would draw a line that
// the design does not show (docs/spec/settings.md#declarations).
func TestAStatusWithoutRowsDrawsNoList(t *testing.T) {
	r, surface := openStatusPage(t)
	if list, ok := listLabeled(r.f.tester.ElementTree(), "연결"); ok {
		t.Fatalf("the Status without a value draws the list %+v", list.Bounds)
	}
	r.call(surface, "runtime.native.call", stateChange([]any{}))
	r.f.settle()
	if list, ok := listLabeled(r.f.tester.ElementTree(), "연결"); ok {
		t.Fatalf("the Status with no rows draws the list %+v", list.Bounds)
	}
	if !r.f.tester.HasText("연결") {
		t.Fatalf("the Status draws no label: %q", r.f.tester.Texts())
	}
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.state", "value": statusRows, "version": 2}})
	r.f.settle()
	if _, ok := listLabeled(r.f.tester.ElementTree(), "연결"); !ok {
		t.Fatal("the Status with rows draws no list")
	}
}
