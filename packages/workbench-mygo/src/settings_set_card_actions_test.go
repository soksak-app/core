package workbench

import "testing"

// The actions of a set card are the buttons of the web set card (settings-components.js setRow and setConfirm, docs/design/settings-projects-plugins.html
// .set-act): Edit is secondary and Done is primary while the set is edited, Delete is ghost, and the confirmation draws Cancel as ghost and Delete
// as danger (docs/spec/settings.md#sidebar-sets).
func TestTheSetCardActionsHaveTheVariantsOfTheWebSetCard(t *testing.T) {
	type want struct {
		name    string
		primary bool
		variant string
	}
	cases := []struct {
		title      string
		editing    bool
		confirming bool
		want       []want
	}{
		{"idle", false, false, []want{
			{"core.settings-tab.edit", false, ""},
			{"core.settings-tab.delete", false, "ghost"},
		}},
		{"edited", true, false, []want{
			{"core.settings-tab.edit", true, ""},
			{"core.settings-tab.delete", false, "ghost"},
		}},
		{"confirming", false, true, []want{
			{"core.settings-tab.confirm-no", false, "ghost"},
			{"core.settings-tab.confirm-yes", false, "danger"},
		}},
	}
	for _, tc := range cases {
		t.Run(tc.title, func(t *testing.T) {
			s := accountsErrorShell(t)
			b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
			set := StoredSet{ID: "set-a", Title: "작업", Sections: []string{}, Layout: "list"}
			if tc.editing {
				s.settingsState.editing = set.ID
			}
			if tc.confirming {
				s.settingsState.confirm.kind = "set"
				s.settingsState.confirm.id = set.ID
			}
			row, err := s.setRow(b, set, nil, "common")
			if err != nil {
				t.Fatal(err)
			}
			for _, w := range tc.want {
				var found *SettingsControl
				for _, control := range row.controls {
					if control.Name == w.name {
						found = control
					}
				}
				if found == nil {
					t.Fatalf("the set card has no %s control", w.name)
				}
				if found.Primary != w.primary || found.variant != w.variant {
					t.Fatalf("%s is primary %v variant %q, want primary %v variant %q", w.name, found.Primary, found.variant, w.primary, w.variant)
				}
			}
		})
	}
}
