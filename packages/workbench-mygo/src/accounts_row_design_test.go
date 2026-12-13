package workbench

import (
	"encoding/json"
	"os"
	"reflect"
	"testing"
	"time"
)

// The state of the region settings-accounts is the state of each shared case, as the page and gpuikit give it
// (docs/spec/cases/account-region-state.json).
func TestTheAccountRegionStateIsTheStateOfEachSharedCase(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/account-region-state.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Zone  string `json:"zone"`
		Cases []struct {
			Name  string `json:"name"`
			Input struct {
				Plugin    string            `json:"plugin"`
				Accounts  []AccountView     `json:"accounts"`
				Kinds     []accountKind     `json:"kinds"`
				Providers []accountProvider `json:"providers"`
				Draft     struct {
					ID   string  `json:"id"`
					Kind *string `json:"kind"`
				} `json:"draft"`
			} `json:"input"`
			State any `json:"state"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	zone, err := time.LoadLocation(file.Zone)
	if err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		draft := accountDraft{id: each.Input.Draft.ID}
		if each.Input.Draft.Kind != nil {
			draft.kind = *each.Input.Draft.Kind
		}
		declared := &accountsDeclaration{Kinds: each.Input.Kinds, Providers: each.Input.Providers}
		encoded, err := json.Marshal(accountRegionState(each.Input.Plugin, each.Input.Accounts, declared, draft, zone))
		if err != nil {
			t.Fatal(err)
		}
		var got any
		if err := json.Unmarshal(encoded, &got); err != nil {
			t.Fatal(err)
		}
		if !reflect.DeepEqual(got, each.State) {
			t.Errorf("%s: the state is %s, want %v", each.Name, encoded, each.State)
		}
	}
}

// The status lists the elements of the region with their row: the login badge, the kind value with its label as its tooltip and the
// removal as an icon-only button (docs/spec/settings.md#plugin-page).
func TestTheStatusListsTheElementsOfTheAccountRegion(t *testing.T) {
	s := accountsErrorShell(t)
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	s.buildAccounts(b, &LoadedPlugin{ID: "agents"}, s.units["agents"].Accounts)
	find := func(name, key string) *SettingsControl {
		for _, control := range b.model.controls {
			if control.Name == name && (key == "" && control.Key == nil || control.Key != nil && *control.Key == key) {
				return control
			}
		}
		t.Fatalf("the status has no %s of the row %q", name, key)
		return nil
	}
	for _, id := range []string{"a1", "a2"} {
		if kind := find("core.settings-tab.account-kind-value", id); kind.Label != "claude" || kind.Title != "Claude Code" {
			t.Errorf("the kind value of %s is %q with the tooltip %q", id, kind.Label, kind.Title)
		}
		if badge := find("core.settings-tab.account-state", id); badge.Label != "-" {
			t.Errorf("the login of %s is %q, want - before its first read", id, badge.Label)
		}
		if remove := find("core.settings-tab.account-remove", id); !remove.iconOnly || remove.Label != id+" 계정 제거" || remove.Command.Name != "core.accounts.remove" {
			t.Errorf("the removal of %s is %+v", id, remove)
		}
	}
	if field := find("core.settings-tab.account-id", ""); !field.mono {
		t.Error("the identifier field is not in the mono font")
	}
	if add := find("core.settings-tab.account-add", ""); !add.Primary || add.Icon != "settings-plus" || !add.Disabled {
		t.Errorf("the button 추가 is %+v, want primary, disabled and with the plus icon", add)
	}
}
