// The shared cases of the values of the rows of the look page (docs/spec/cases/settings-row-values.json,
// docs/spec/settings.md#scope-of-a-control) run against the settings tab of the mygo workbench: each case starts a shell whose host stores
// the common settings of the case and shows no project, opens the look page, and compares the value that the control of each key of the
// case shows in the controls of core.settings-tab with the case.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
)

// rowControl is a control of core.settings-tab with the value that it shows.
type rowControl struct {
	Name  string  `json:"name"`
	Key   *string `json:"key"`
	On    *bool   `json:"on"`
	Value *string `json:"value"`
}

// shownRows returns the value that the control of each of keys shows in the controls of core.settings-tab: the theme of the selected
// swatch, the state of a switch, and the value of a choice, the value of a Select or of the segment that is on, which the status
// reports as text and the declaration as JSON, so a choice reads as a number when its text is one.
func shownRows(t *testing.T, f *shellFixture, keys []string) map[string]any {
	t.Helper()
	tab := status[struct {
		Controls []rowControl `json:"controls"`
	}](t, f, "core.settings-tab")
	rows := map[string]any{}
	for _, control := range tab.Controls {
		if control.Key == nil {
			continue
		}
		key := *control.Key
		if control.Name == "core.settings-tab.theme" {
			if control.On != nil && *control.On {
				rows["theme"] = strings.TrimPrefix(key, "theme:")
			}
			continue
		}
		if !slices.Contains(keys, key) {
			continue
		}
		switch control.Name {
		case "core.settings-tab.set":
			if control.On != nil {
				rows[key] = *control.On
			}
		// A segment of a Segmented reports its value and whether it is on; the segment that is on shows the value of its row.
		case "core.settings-tab.choice":
			if control.Value == nil || (control.On != nil && !*control.On) {
				continue
			}
			var number float64
			if err := json.Unmarshal([]byte(*control.Value), &number); err == nil {
				rows[key] = number
			} else {
				rows[key] = *control.Value
			}
		}
	}
	return rows
}

// contract: settings.rows.show-the-stored-value
func TestEachSharedRowValueCaseShowsTheValueOfEachRow(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-row-values.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name   string         `json:"name"`
			Common map[string]any `json:"common"`
			Rows   map[string]any `json:"rows"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-row-values.json: %v", err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			f := newShell(t, &storedHost{common: c.Common})
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.nav", map[string]any{"page": "look"})
			keys := []string{}
			for key := range c.Rows {
				keys = append(keys, key)
			}
			// The values of the case are compared as JSON, so a number is the same whatever its Go type.
			raw, err := json.Marshal(shownRows(t, f, keys))
			if err != nil {
				t.Fatal(err)
			}
			var rows map[string]any
			if err := json.Unmarshal(raw, &rows); err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(rows, c.Rows) {
				t.Fatalf("the rows show %v, want %v", rows, c.Rows)
			}
		})
	}
}
