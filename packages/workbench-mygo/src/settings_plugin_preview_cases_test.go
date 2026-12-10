package workbench

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"testing"
)

// previewCaseFile is docs/spec/cases/settings-plugin-preview.json: the plugin state of a window that loads no plugin, the rows of
// Browse and the pages before installation (docs/spec/settings.md#browse, docs/spec/settings.md#plugin-page).
type previewCaseFile struct {
	Description string          `json:"description"`
	State       json.RawMessage `json:"state"`
	Refusal     json.RawMessage `json:"refusal"`
	Rows        []struct {
		Name     string      `json:"name"`
		Plugin   string      `json:"plugin"`
		Position int         `json:"position"`
		Title    string      `json:"title"`
		Badges   [][2]string `json:"badges"`
		About    string      `json:"about"`
		Meta     string      `json:"meta"`
		Action   [2]string   `json:"action"`
	} `json:"rows"`
	Pages []struct {
		Name    string          `json:"name"`
		Plugin  string          `json:"plugin"`
		Title   string          `json:"title"`
		Badges  [][2]string     `json:"badges"`
		Meta    string          `json:"meta"`
		Install string          `json:"install"`
		Info    [][2]string     `json:"info"`
		Needs   json.RawMessage `json:"needs"`
		Note    string          `json:"note"`
	} `json:"pages"`
}

// previewCaseShell returns the case file and a shell whose plugin operations read the plugin state of the file, on the page page.
func previewCaseShell(t *testing.T, page string) (*previewCaseFile, *Shell) {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/settings-plugin-preview.json")
	if err != nil {
		t.Fatal(err)
	}
	var file previewCaseFile
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-plugin-preview.json: %v", err)
	}
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	s := &Shell{settings: store, settingsState: newSettingsTab(), contributions: NewContributions()}
	s.settingsState.page = page
	s.pluginOperations = NewPluginOperations(nil, nil, func() []LoadedPlugin { return nil }, func() map[string]bool { return nil },
		func() map[string]string { return nil }, func() {})
	s.pluginOperations.state = &PluginsState{}
	if err := json.Unmarshal(file.State, s.pluginOperations.state); err != nil {
		t.Fatal(err)
	}
	if message := s.pluginOperations.Status().Error; message != nil {
		t.Fatalf("the plugin state of the file is refused: %s", *message)
	}
	return &file, s
}

// previewBuilder is an empty builder of a page of the settings tab.
func previewBuilder() *settingsBuilder {
	return &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
}

// badgePairs returns the badges of controls as [text, tone].
func badgePairs(controls []*SettingsControl) [][2]string {
	pairs := [][2]string{}
	for _, control := range controls {
		if control.kind == controlBadge {
			pairs = append(pairs, [2]string{control.Label, control.tone})
		}
	}
	return pairs
}

// Every case of rows gives the row of Browse at its position in the default order: its name, badges, description, meta line and
// action (docs/spec/settings.md#browse).
// contract: settings.plugins.page-before-installation
func TestEachSharedPreviewCaseShowsTheRowOfBrowse(t *testing.T) {
	file, s := previewCaseShell(t, "browse")
	b := previewBuilder()
	if err := s.buildBrowse(b); err != nil {
		t.Fatalf("the page Browse is refused: %v", err)
	}
	var rows []settingsRow
	for _, group := range b.model.groups {
		for _, row := range group.rows {
			if row.catalog {
				rows = append(rows, row)
			}
		}
	}
	for _, c := range file.Rows {
		t.Run(c.Name, func(t *testing.T) {
			if c.Position >= len(rows) {
				t.Fatalf("찾아보기 shows no row at %d", c.Position)
			}
			row := rows[c.Position]
			// A row of Browse is settingsPluginRow: the name button and the badges on its name line, the description and the meta line
			// under it, and the install action or state as its controls.
			last := row.controls[len(row.controls)-1]
			var action [2]string
			badges := badgePairs(row.badges)
			switch last.kind {
			case controlBadge:
				action = [2]string{last.Label, last.tone}
			default:
				action = [2]string{last.Label, "primary"}
			}
			about, meta := "", row.catalogLines[len(row.catalogLines)-1].Label
			if len(row.catalogLines) > 1 {
				about = row.catalogLines[0].Label
			}
			drawn := map[string]any{"plugin": row.markID, "title": row.catalogName.Label, "badges": badges, "about": about, "meta": meta, "action": action}
			want := map[string]any{"plugin": c.Plugin, "title": c.Title, "badges": c.Badges, "about": c.About, "meta": c.Meta, "action": c.Action}
			if len(c.Badges) == 0 {
				want["badges"] = [][2]string{}
			}
			for _, field := range []string{"plugin", "title", "badges", "about", "meta", "action"} {
				if !reflect.DeepEqual(drawn[field], want[field]) {
					t.Errorf("%s is %v, want %v", field, drawn[field], want[field])
				}
			}
		})
	}
}

// Every case of pages gives the page that core.settings-tab.plugin opens for a catalog plugin that is not installed: its card row, its
// install button, its info rows, its row Requires and the note under the box (docs/spec/settings.md#plugin-page).
// contract: settings.plugins.page-before-installation
func TestEachSharedPreviewCaseShowsThePageBeforeInstallation(t *testing.T) {
	file, _ := previewCaseShell(t, "browse")
	for _, c := range file.Pages {
		t.Run(c.Name, func(t *testing.T) {
			_, s := previewCaseShell(t, "plugin")
			s.settingsState.chosen = c.Plugin
			s.settingsState.back = "browse"
			b := previewBuilder()
			if err := s.buildPluginTab(b); err != nil {
				t.Fatalf("the page of %s is refused: %v", c.Plugin, err)
			}
			var box *settingsGroup
			for i := range b.model.groups {
				if b.model.groups[i].note != "" {
					box = &b.model.groups[i]
				}
			}
			if box == nil || len(box.rows) == 0 {
				t.Fatalf("the page of %s has no box with a note", c.Plugin)
			}
			card := box.rows[0]
			last := card.controls[len(card.controls)-1]
			var info [][2]string
			var needs any
			for _, row := range box.rows[1:] {
				if row.name != "필요" {
					info = append(info, [2]string{row.name, row.description})
					continue
				}
				if len(row.controls) == 0 {
					needs = row.description
					continue
				}
				pairs := [][2]string{}
				for i := 0; i+1 < len(row.controls); i += 2 {
					pairs = append(pairs, [2]string{row.controls[i].Label, row.controls[i+1].Label})
				}
				needs = pairs
			}
			var wantNeeds any
			var text string
			if err := json.Unmarshal(c.Needs, &text); err == nil {
				wantNeeds = text
			} else {
				var pairs [][2]string
				if err := json.Unmarshal(c.Needs, &pairs); err != nil {
					t.Fatalf("needs of the case: %v", err)
				}
				wantNeeds = pairs
			}
			wantBadges := c.Badges
			if len(wantBadges) == 0 {
				wantBadges = [][2]string{}
			}
			drawn := map[string]any{"title": card.name, "badges": badgePairs(card.badges), "meta": card.description, "install": last.Label,
				"info": info, "needs": needs, "note": box.note}
			want := map[string]any{"title": c.Title, "badges": wantBadges, "meta": c.Meta, "install": c.Install, "info": c.Info, "needs": wantNeeds,
				"note": c.Note}
			for _, field := range []string{"title", "badges", "meta", "install", "info", "needs", "note"} {
				if !reflect.DeepEqual(drawn[field], want[field]) {
					t.Errorf("%s is %v, want %v", field, drawn[field], want[field])
				}
			}
		})
	}
}
