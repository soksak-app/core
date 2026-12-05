// The shared cases of core.settings.theme (docs/spec/cases/settings-theme.json, docs/spec/settings.md#values) run against the shell of
// the mygo workbench: each case starts a shell whose host stores the common settings of the case, runs core.settings.theme with the
// parameters of the case, and compares the refusal and the common settings that the host stores with the case.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

// contract: settings.theme.writes-the-shape
func TestEachSharedSettingsThemeCaseStoresTheThemeWithItsShapeOrRefusesIt(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-theme.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name     string         `json:"name"`
			Settings map[string]any `json:"settings"`
			Params   map[string]any `json:"params"`
			Error    *string        `json:"error"`
			Stored   map[string]any `json:"stored"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-theme.json: %v", err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			stored := &storedHost{common: c.Settings}
			f := newShell(t, stored)
			before := len(stored.settings)
			err := f.finish("core.settings.theme", c.Params)
			writes := len(stored.settings) - before
			if c.Error != nil {
				if err == nil || err.Error() != *c.Error {
					t.Fatalf("core.settings.theme answered %v, not %s", err, *c.Error)
				}
				if writes != 0 {
					t.Fatalf("a refused request was stored in %d writes", writes)
				}
			} else {
				if err != nil {
					t.Fatalf("core.settings.theme answered %v", err)
				}
				if writes != 1 {
					t.Fatalf("the request was stored in %d writes", writes)
				}
			}
			// The values that the host stores are compared as JSON, so a number is the same whatever its Go type.
			raw, err := json.Marshal(stored.common)
			if err != nil {
				t.Fatal(err)
			}
			var common map[string]any
			if err := json.Unmarshal(raw, &common); err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(common, c.Stored) {
				t.Fatalf("the stored common settings are %v, want %v", common, c.Stored)
			}
		})
	}
}
