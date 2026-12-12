package workbench_test

import (
	"encoding/json"
	"os"
	"slices"
	"testing"
)

// The identifier of the new account row around an add, the shared cases docs/spec/cases/account-add-draft.json
// (docs/spec/plugins.md#accounts): the field reports the identifier, the button Add runs the add, a finished add empties the
// identifier before a frame shows the record that it stored, so the error display of the identifier records nothing for it, and a
// refused add keeps the identifier.
func TestTheIdentifierOfTheNewAccountRowAroundAnAddAsTheSharedCasesSay(t *testing.T) {
	raw, err := os.ReadFile("../../../docs/spec/cases/account-add-draft.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name, ID, Kind, Identifier string
			Records, Stored            []string
			Homes                      []struct{ ID, Kind string }
			Errors                     *[]string
		}
	}
	if err := json.Unmarshal(raw, &file); err != nil {
		t.Fatal(err)
	}
	for _, item := range file.Cases {
		// The host refuses the home of another kind that another application created with that kind, as the shared root does.
		refused := map[string]string{}
		for _, home := range item.Homes {
			if home.Kind != item.Kind {
				refused[home.ID] = "the home of account " + home.ID + " holds an account of kind " + home.Kind
			}
		}
		host := &accountsHost{refused: refused, runs: []accountAnswer{{stdout: loggedOut}, {stdout: loggedOut}, {stdout: loggedOut}}}
		records := []map[string]any{}
		for _, id := range item.Records {
			records = append(records, map[string]any{"id": id, "kind": "claude"})
		}
		f := accountsShell(t, host, records)
		f.click("core.chrome.settings", "")
		f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
		f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
		f.run("core.settings-tab.account-kind", map[string]any{"plugin": "agents", "kind": item.Kind})
		f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": item.ID})
		f.settle()
		f.shownRecords()
		// The button Add stands under the fold of the pane in the window of the fixture, so the pane is scrolled to it as a person
		// scrolls to it before the press.
		revealInPane(f, f.box("core.settings-tab.account-add", ""))
		// The press takes no check of the recorded errors: a refused add records its error, and the frames of the add are read with
		// their records.
		f.clickQuiet("core.settings-tab.account-add", "")
		var errors []string
		for range 2 {
			for _, record := range f.shownRecords() {
				if record.where == "settings account-id:agents" {
					errors = append(errors, record.text)
				}
			}
		}
		var stored []string
		for _, row := range f.accounts().Accounts {
			stored = append(stored, row.ID)
		}
		if !slices.Equal(stored, item.Stored) {
			t.Errorf("%s: the records are %q, want %q", item.Name, stored, item.Stored)
		}
		field := f.control("core.settings-tab.account-id")
		if len(field) != 1 || field[0].Value == nil || *field[0].Value != item.Identifier {
			t.Errorf("%s: the identifier field is %+v, want %q", item.Name, field, item.Identifier)
		}
		if item.Errors != nil && !slices.Equal(errors, *item.Errors) {
			t.Errorf("%s: the error display of the identifier recorded %q, want %q", item.Name, errors, *item.Errors)
		}
	}
}
