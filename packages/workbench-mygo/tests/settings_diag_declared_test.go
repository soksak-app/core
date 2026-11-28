package workbench_test

import (
	"encoding/json"
	"os"
	"testing"
)

// The page diag is declared in settingsPages only: rows.pages does not list it, and its menu entry takes the icon of that declaration
// (docs/spec/settings.md#menu).
func TestTheDiagnosticsPageIsDeclaredOutsideRowsPages(t *testing.T) {
	raw, err := os.ReadFile("../src/workbench.json")
	if err != nil {
		t.Fatal(err)
	}
	var declaration struct {
		Rows struct {
			Pages []struct {
				ID string `json:"id"`
			} `json:"pages"`
		} `json:"rows"`
		SettingsPages []struct {
			ID   string `json:"id"`
			Icon string `json:"icon"`
		} `json:"settingsPages"`
	}
	if err := json.Unmarshal(raw, &declaration); err != nil {
		t.Fatal(err)
	}
	for _, page := range declaration.Rows.Pages {
		if page.ID == "diag" {
			t.Fatal("rows.pages still lists the page diag, which settingsPages declares")
		}
	}
	for _, page := range declaration.SettingsPages {
		if page.ID == "diag" && page.Icon == "settings-diag" {
			return
		}
	}
	t.Fatal("settingsPages does not declare the page diag with the icon settings-diag")
}
