package workbench

import (
	"encoding/json"
	"strings"
	"testing"
)

// accountsErrorShell builds a shell whose plugin agents declares accounts and stores the account a1 with a Korean name of the kind claude, so
// the listing of its accounts reads the stored records (docs/spec/plugins.md#accounts).
func accountsErrorShell(t *testing.T) *Shell {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	unit := &installedUnit{
		ID:       "agents",
		Accounts: &accountsDeclaration{Kinds: []accountKind{{Value: "claude", Label: "Claude Code"}}},
		Data:     map[string]dataDeclaration{"accounts": {Schema: json.RawMessage(`{"type":"array"}`)}},
	}
	// The region of the accounts needs the declared names and no seat, since the test draws no frame.
	// The page records the error lines of its fields through the error display; this shell keeps no record of them.
	s := &Shell{settings: store, settingsState: newSettingsTab(), units: map[string]*installedUnit{"agents": unit}, errors: NewShownErrors(func(string) {})}
	s.surfaces.pluginData = map[string]map[string]json.RawMessage{"agents": {
		"accounts": json.RawMessage(`{"format":1,"value":[{"id":"a1","kind":"claude"},{"id":"a2","kind":"claude"}]}`),
	}}
	s.accounts = NewAccounts(s)
	return s
}

// The status of an account carries the text of the failure of its last status run, and null for an account whose run read its state
// (docs/spec/plugins.md#accounts).
func TestTheAccountListCarriesTheErrorOfTheLastStatusRun(t *testing.T) {
	s := accountsErrorShell(t)
	const failure = "account a1: status exited with 1: no login"
	s.accounts.statusErrors = map[string]map[string]string{"agents": {"a1": failure}}
	views, err := s.accounts.List("agents")
	if err != nil {
		t.Fatalf("the accounts are refused: %v", err)
	}
	if len(views) != 2 {
		t.Fatalf("the listing has %d accounts, want 2", len(views))
	}
	if views[0].Error == nil || *views[0].Error != failure {
		t.Fatalf("the error of a1 is %v, want %q", views[0].Error, failure)
	}
	if views[1].Error != nil {
		t.Fatalf("the error of a2 is %q, want null: its last run read no failure", *views[1].Error)
	}
	encoded, err := json.Marshal(views[1])
	if err != nil {
		t.Fatalf("the account is refused by json: %v", err)
	}
	if !strings.Contains(string(encoded), `"error":null`) {
		t.Fatalf("the status of a2 is %s, want an error member that is null", encoded)
	}
}

// The row of an account whose last status run failed draws the failure text as its error line, under its label and before its usage
// (docs/spec/plugins.md#accounts).
func TestTheAccountRowDrawsTheErrorOfItsLastStatusRun(t *testing.T) {
	s := accountsErrorShell(t)
	const failure = "account a1: status exited with 1: no login"
	s.accounts.statusErrors = map[string]map[string]string{"agents": {"a1": failure}}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	s.buildAccounts(b, &LoadedPlugin{ID: "agents"}, s.units["agents"].Accounts)
	errors := map[string]string{}
	for _, control := range b.model.controls {
		if control.Name == "core.settings-tab.account" {
			errors[*control.Key] = control.Label
		}
	}
	if len(errors) != 2 || !strings.HasSuffix(errors["a1"], failure) || strings.Contains(errors["a2"], "account a") {
		t.Fatalf("the rows show %q, want the failure %q in the row of a1 alone", errors, failure)
	}
}
