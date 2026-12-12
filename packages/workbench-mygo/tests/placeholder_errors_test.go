// The placeholders of the reasons params and unread state a failure, so the card shows a state label and the error display shows their
// line at the place of the surface while a drawn card shows the placeholder (docs/spec/plugins.md#plugins-that-are-not-loaded).
package workbench_test

import (
	"encoding/json"
	"errors"
	"slices"
	"testing"
)

// placeholderRow returns the entry of core.surfaces of the tab, or nil when the status does not list it.
func placeholderRow(t *testing.T, f *tabShell, tab string) map[string]any {
	t.Helper()
	for _, row := range status[[]map[string]any](t, f.shellFixture, "core.surfaces") {
		if row["surface"] == tab {
			return row
		}
	}
	return nil
}

// toastTitles returns the titles of the shown toasts.
func toastTitles(f *tabShell) []string {
	var titles []string
	for _, toast := range f.toasts() {
		titles = append(titles, toast.Title)
	}
	return titles
}

// placeholderShown checks that the card of the tab shows the unreadable-card state label (the literal in surfaces.go) without an action, that the error display shows
// title once and records text once at the place of the tab, and that closing the tab withdraws the error without a second record.
func placeholderShown(t *testing.T, f *tabShell, tab, plugin, title, text string) {
	t.Helper()
	where := "surface " + tab + " placeholder"
	if records := f.shownRecords(); !slices.Equal(records, []shownRecord{{where, text}}) {
		t.Fatalf("the error display recorded %v, want %q at %q once", records, text, where)
	}
	if titles := toastTitles(f); !slices.Equal(titles, []string{title}) {
		t.Fatalf("the toasts are %q, want %q once", titles, title)
	}
	texts := f.tester.Texts()
	if !slices.Contains(texts, "열 수 없음") || slices.Contains(texts, text) {
		t.Fatalf("the card shows %q, want the state label 열 수 없음 in place of the line", texts)
	}
	if f.has("core.card.placeholder-action", plugin) {
		t.Fatal("the placeholder shows an action")
	}
	f.run(t, "core.layout.close", `{"tab":"`+tab+`"}`)
	if titles := toastTitles(f); len(titles) != 0 {
		t.Fatalf("closing the tab left the toasts %q", titles)
	}
	if records := f.shownRecords(); len(records) != 0 {
		t.Fatalf("closing the tab recorded %v", records)
	}
}

// contract: placeholder.params-is-an-error
func TestAStoredTabWhoseParamsDoNotMatchItsPluginIsAnErrorPlaceholder(t *testing.T) {
	stored := tab("tab-aaaaaa", "notes")
	stored["params"] = map[string]any{"path": 5}
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(stored)}})
	f.declared = []shownRecord{{"surface tab-aaaaaa placeholder", "notes 1.0.0 탭의 인자가 선언과 맞지 않습니다: params do not match notes surface.params"}}
	f.open(t)
	row := placeholderRow(t, f, "tab-aaaaaa")
	if row == nil || row["plugin"] != "notes" || row["placeholder"] != "params" || row["kind"] != "tab" || row["visible"] != true {
		t.Fatalf("core.surfaces lists the tab as %v, want the placeholder params of notes", row)
	}
	title := "notes 1.0.0 탭의 인자가 선언과 맞지 않습니다"
	placeholderShown(t, f, "tab-aaaaaa", "notes", title, title+": params do not match notes surface.params")
}

// contract: placeholder.unread-is-an-error
func TestAPlaceholderWhoseInstallStateCannotBeReadIsAnError(t *testing.T) {
	stored := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "absent"))},
		failing: map[string]error{"pluginsState": errors.New("installed.json is not valid JSON")}}
	f := newTabShell(t, stored)
	f.declared = []shownRecord{{"surface tab-aaaaaa placeholder", "absent 플러그인의 설치 상태를 읽지 못했습니다."}}
	f.open(t)
	if row := placeholderRow(t, f, "tab-aaaaaa"); row == nil || row["placeholder"] != "unread" {
		t.Fatalf("core.surfaces lists the tab as %v, want the placeholder unread", row)
	}
	// The failed read shows its own error as well; the placeholder adds the error of its line at its place.
	text := "absent 플러그인의 설치 상태를 읽지 못했습니다."
	where := "surface tab-aaaaaa placeholder"
	records := f.shownRecords()
	if !slices.Contains(records, shownRecord{where, text}) {
		t.Fatalf("the error display recorded %v, want %q at %q", records, text, where)
	}
	if titles := toastTitles(f); !slices.Contains(titles, text) {
		t.Fatalf("the toasts are %q, want %q", titles, text)
	}
	if texts := f.tester.Texts(); !slices.Contains(texts, "열 수 없음") {
		t.Fatalf("the card shows %q, want the unread state label 열 수 없음", texts)
	}
	if f.has("core.card.placeholder-action", "absent") {
		t.Fatal("the placeholder shows an action")
	}
	f.run(t, "core.layout.close", `{"tab":"tab-aaaaaa"}`)
	if titles := toastTitles(f); slices.Contains(titles, text) {
		t.Fatalf("closing the tab left the toast %q", text)
	}
	for _, record := range f.shownRecords() {
		if record.where == where {
			t.Fatalf("closing the tab recorded %v", record)
		}
	}
}

// The rows of core.surfaces follow the layout that the window holds, not a drawn frame: the placeholder of the active tab of a plugin that
// is not loaded is listed as soon as the project opens, before a frame draws its plane, and the frames that draw it list it once
// (docs/spec/exposure.md#plugin-processes).
// contract: surfaces.placeholder-rows-before-the-first-frame
func TestTheSurfacesStatusListsAPlaceholderBeforeTheFirstFrameOfItsLayout(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "absent"))}})
	f.shell.Registry().RunLater("core.project.activate", json.RawMessage(`{"id":"prj-a"}`), func(_ any, err error) {
		if err != nil {
			t.Error(err)
		}
	})
	// The later steps of the activation run, and no frame draws the plane of the project.
	f.pending.drain(t)
	row := placeholderRow(t, f, "tab-aaaaaa")
	if row == nil || row["plugin"] != "absent" || row["placeholder"] != "missing" || row["kind"] != "tab" || row["visible"] != true {
		t.Fatalf("before the first frame core.surfaces lists the tab as %v, want the placeholder missing of absent", row)
	}
	f.settle()
	listed := 0
	for _, row := range status[[]map[string]any](t, f.shellFixture, "core.surfaces") {
		if row["surface"] == "tab-aaaaaa" {
			listed++
		}
	}
	if listed != 1 {
		t.Fatalf("after the frames core.surfaces lists the tab %d times, want once", listed)
	}
}
