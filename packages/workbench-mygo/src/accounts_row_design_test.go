package workbench

import "testing"

// The row of an account shows its login as a badge and its removal as an icon-only close button titled with the account identifier
// (docs/spec/settings.md#plugin-page).
func TestTheAccountRowDrawsItsLoginAsABadgeAndItsRemovalAsAnIconButton(t *testing.T) {
	s := accountsErrorShell(t)
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	s.buildAccounts(b, &LoadedPlugin{ID: "agents"}, s.units["agents"].Accounts)
	var rows []*accountRow
	for _, control := range b.model.controls {
		if control.Name == "core.settings-tab.account" {
			rows = append(rows, control.account)
		}
	}
	if len(rows) != 2 {
		t.Fatalf("the group Accounts draws %d account rows, want 2", len(rows))
	}
	names := []string{"a1", "a2"}
	for i, row := range rows {
		badge := row.login
		var remove *SettingsControl
		for _, control := range row.controls {
			if control.Name == "core.settings-tab.account-remove" {
				remove = control
			}
		}
		if badge == nil {
			t.Fatalf("the row of %s has no login badge, want one of 로그인됨 (ok) or 로그인 안 됨 (neutral)", names[i])
		}
		if badge.tone != "ok" && badge.tone != "neutral" {
			t.Fatalf("the login badge of %s has tone %q, want ok or neutral", names[i], badge.tone)
		}
		if remove == nil {
			t.Fatalf("the row of %s has no removal button", names[i])
		}
		// The label of an icon-only button is its accessible name and its tip, so the label carries the identifier of the account.
		if want := names[i] + " 계정 제거"; !remove.iconOnly || remove.Label != want {
			t.Fatalf("the removal of %s is iconOnly %v with label %q, want an icon-only button labelled %q", names[i], remove.iconOnly, remove.Label, want)
		}
	}
}
