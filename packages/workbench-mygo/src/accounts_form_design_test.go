package workbench

import "testing"

// The new-account form of the group Accounts: the identifier field is in the mono font, and the add button core.settings-tab.account-add is the primary button with
// the plus icon (docs/spec/settings.md#plugin-page).
func TestTheNewAccountFormDrawsItsFieldInMonoAndItsButtonAsPrimaryWithPlus(t *testing.T) {
	s := accountsErrorShell(t)
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	s.buildAccounts(b, &LoadedPlugin{ID: "agents"}, s.units["agents"].Accounts)
	find := func(name string) *SettingsControl {
		for _, control := range b.model.controls {
			if control.Name == name {
				return control
			}
		}
		t.Fatalf("the group Accounts has no control %s", name)
		return nil
	}
	if field := find("core.settings-tab.account-name"); !field.mono {
		t.Fatalf("the identifier field is not in the mono font")
	}
	if add := find("core.settings-tab.account-add"); !add.Primary || add.Icon != "settings-plus" {
		t.Fatalf("the button 추가 is primary %v with icon %q, want primary with the settings-plus icon", add.Primary, add.Icon)
	}
}
