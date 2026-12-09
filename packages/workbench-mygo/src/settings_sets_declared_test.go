package workbench

import (
	"encoding/json"
	"testing"
)

// setsModel builds the page Sets on a store with one set, from a catalog that the change edits, with the set editEdit in edit, and returns
// its groups.
func setsModel(t *testing.T, change func(page map[string]any), editing string) []settingsGroup {
	t.Helper()
	store, err := NewSettingsStore(nil, func(string, map[string]any, []string, func()) {})
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	if err := store.Set(map[string]any{"sets": []any{map[string]any{"id": "set-1", "title": "A", "sections": []any{}, "layout": "list"}}}, "common"); err != nil {
		t.Fatalf("the set is refused: %v", err)
	}
	for i, raw := range store.Catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != "sets" {
			continue
		}
		change(page)
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		store.Catalog.SettingsPages[i] = edited
	}
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	s.settingsState.editing = editing
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildSets(b); err != nil {
		t.Fatalf("the page Sets is refused: %v", err)
	}
	return b.model.groups
}

// itemsOf returns the controls of the groups that have the name.
func controlNames(groups []settingsGroup) map[string]bool {
	names := map[string]bool{}
	for _, group := range groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				names[control.Name] = true
			}
		}
	}
	return names
}

// The page Sets is drawn from its declaration: the label of its section and the SetList item, which draws the set rows and the button New set
// (docs/spec/settings.md#sidebar-sets).
func TestTheSetsPageIsDrawnFromItsDeclaration(t *testing.T) {
	section := func(page map[string]any) map[string]any { return page["sections"].([]any)[0].(map[string]any) }
	groups := setsModel(t, func(page map[string]any) { section(page)["label"] = "선언된 묶음" }, "")
	if len(groups) != 1 || groups[0].name != "선언된 묶음" {
		t.Fatalf("the group of Sets is %+v, want the declared section label 선언된 묶음", groups)
	}
	names := controlNames(setsModel(t, func(page map[string]any) {
		items := section(page)["items"].([]any)
		section(page)["items"] = items[1:]
	}, ""))
	if names["core.settings-tab.create"] {
		t.Fatal("the page Sets draws the button 새 세트 without its SetList item")
	}
}

// The editor of the edited set follows its row, and the button New set is the last row, as the design's renderSets draws them.
func TestTheEditorFollowsTheRowOfTheEditedSet(t *testing.T) {
	groups := setsModel(t, func(page map[string]any) {}, "set-1")
	rows := groups[0].rows
	index := -1
	for i, row := range rows {
		if row.key == "set-1" {
			index = i
		}
	}
	if index < 0 || index+1 >= len(rows) || rows[index+1].name != "이름" {
		t.Fatalf("the row after the edited set is not its editor: rows %+v", rows)
	}
	last := rows[len(rows)-1]
	if len(last.controls) != 1 || last.controls[0].Name != "core.settings-tab.create" {
		t.Fatalf("the last row is not the button 새 세트: %+v", last)
	}
}

// The editor of the edited set has no group title of its own: its rows stand in the group of the page.
func TestTheEditorOfTheEditedSetHasNoGroupTitle(t *testing.T) {
	groups := setsModel(t, func(page map[string]any) {}, "set-1")
	for _, group := range groups {
		if group.name == "세트 편집: A" {
			t.Fatalf("the editor of the edited set draws the group title %q", group.name)
		}
	}
}
