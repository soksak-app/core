package workbench

import (
	"encoding/json"
	"testing"
)

// Every choice that the store accepts for the setting language has a declared value with its label, so the page of the declaration
// offers each of them (docs/spec/settings.md#values and docs/spec/settings.md#declarations).
func TestEveryLanguageChoiceHasADeclaredLabel(t *testing.T) {
	var declaration struct {
		MenuLanguages []CatalogLanguage `json:"menuLanguages"`
		SettingsPages []json.RawMessage `json:"settingsPages"`
	}
	if err := json.Unmarshal(workbenchFile, &declaration); err != nil {
		t.Fatal(err)
	}
	catalog := &SettingsCatalog{MenuLanguages: declaration.MenuLanguages}
	labels := map[string]bool{}
	for _, raw := range declaration.SettingsPages {
		var page DeclaredPage
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		for _, section := range page.Sections {
			for _, item := range section.Items {
				if item.Key != "language" {
					continue
				}
				for _, value := range item.Values {
					labels[declaredText(value.Value)] = true
				}
			}
		}
	}
	accepted := catalog.choices("language")
	if len(accepted) < 2 {
		t.Fatalf("the store accepts the language choices %q; want auto and the menu languages", accepted)
	}
	for _, choice := range accepted {
		if !labels[choice] {
			t.Fatalf("the store accepts the language choice %s, which no value of the declared language item labels", choice)
		}
	}
}
