package workbench_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"reflect"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// settingsTabCommandCases is the file of the shared cases of the commands of the settings tab and of the sidebar choices
// (docs/spec/cases/settings-tab-commands.json, docs/spec/settings.md#browse, #saving-and-undo and #sidebar-choices).
type settingsTabCommandCases struct {
	Description string `json:"description"`
	Sets        []any  `json:"sets"`
	Browse      []struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
		Browse map[string]any `json:"browse"`
		Error  *caseRefusal   `json:"error"`
	} `json:"browse"`
	Search []struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
		Query  *string        `json:"query"`
		Error  *caseRefusal   `json:"error"`
	} `json:"search"`
	Link []struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
		Links  []any          `json:"links"`
		Error  *caseRefusal   `json:"error"`
	} `json:"link"`
	Undo []struct {
		Name  string         `json:"name"`
		Tab   string         `json:"tab"`
		Value bool           `json:"value"`
		Undo  map[string]any `json:"undo"`
	} `json:"undo"`
	Closed []struct {
		Name    string         `json:"name"`
		Command string         `json:"command"`
		Params  map[string]any `json:"params"`
		Error   *caseRefusal   `json:"error"`
	} `json:"closed"`
	Behind []struct {
		Name    string         `json:"name"`
		Command string         `json:"command"`
		Params  map[string]any `json:"params"`
		Member  string         `json:"member"`
		Value   any            `json:"value"`
	} `json:"behind"`
	Toasts []struct {
		Name    string         `json:"name"`
		Command string         `json:"command"`
		Params  map[string]any `json:"params"`
		Undo    map[string]any `json:"undo"`
	} `json:"toasts"`
}

// caseRefusal is the refusal of a request of a case: its code and its message.
type caseRefusal struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

// readSettingsTabCommandCases reads the shared cases and refuses a member that the reader does not know.
func readSettingsTabCommandCases(t *testing.T) settingsTabCommandCases {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/settings-tab-commands.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file settingsTabCommandCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-tab-commands.json: %v", err)
	}
	return file
}

// refusalOf is the refusal of the answer err as a case states it, or nil for a command that ran; an error that is no refusal of the
// registry has the code 0, which no case states.
func refusalOf(err error) *caseRefusal {
	if err == nil {
		return nil
	}
	var refused *workbench.Refusal
	if errors.As(err, &refused) {
		return &caseRefusal{Code: refused.Code, Message: refused.Message}
	}
	return &caseRefusal{Message: err.Error()}
}

// settingsTabStatus is the status core.settings-tab of the window as a JSON value, or nil while the window shows no settings tab.
func (f *shellFixture) settingsTabStatus() map[string]any {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.settings-tab")
	if err != nil {
		f.t.Fatal(err)
	}
	status, _ := asJSON(f.t.(*testing.T), value).(map[string]any)
	return status
}

// browseChoices is the member browse of the status core.settings-tab without the number of the shown rows.
func (f *shellFixture) browseChoices() map[string]any {
	f.t.Helper()
	browse, _ := f.settingsTabStatus()["browse"].(map[string]any)
	delete(browse, "shown")
	return browse
}

// commandCasesShell is a window whose common settings hold the sets of the cases, no link and dim false, and which loaded the plugin
// acme with a surface.
func commandCasesShell(t *testing.T, file settingsTabCommandCases) *shellFixture {
	t.Helper()
	stored := acme()
	stored.common = map[string]any{"sets": asJSON(t, file.Sets), "links": []any{}, "dim": false}
	return newShell(t, stored)
}

// contract: settings-tab.browse.keeps-the-choices
func TestEachSharedBrowseAndSearchCaseKeepsTheChoicesOrIsRefused(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	f.run("core.settings.open", map[string]any{})
	for _, item := range file.Browse {
		before := f.browseChoices()
		got := refusalOf(f.finish("core.settings-tab.browse", item.Params))
		if !reflect.DeepEqual(got, item.Error) {
			t.Fatalf("%s: the browse answered %+v, want %+v", item.Name, got, item.Error)
		}
		if page := f.settingsTabStatus()["page"]; page != "browse" {
			t.Fatalf("%s: the page is %v, want browse", item.Name, page)
		}
		want := before
		if item.Error == nil {
			want = item.Browse
		}
		if got := f.browseChoices(); !reflect.DeepEqual(got, asJSON(t, want)) {
			t.Fatalf("%s: the status reports browse %v, want %v", item.Name, got, want)
		}
	}
	for _, item := range file.Search {
		before := f.settingsTabStatus()["query"]
		got := refusalOf(f.finish("core.settings-tab.search", item.Params))
		if !reflect.DeepEqual(got, item.Error) {
			t.Fatalf("%s: the search answered %+v, want %+v", item.Name, got, item.Error)
		}
		want := before
		if item.Error == nil {
			want = *item.Query
		}
		if got := f.settingsTabStatus()["query"]; got != want {
			t.Fatalf("%s: the status reports query %v, want %v", item.Name, got, want)
		}
	}
}

// contract: settings.link.refusals
func TestEachSharedLinkCaseStoresTheLinksOrIsRefused(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	links := func() any {
		f.host.mu.Lock()
		defer f.host.mu.Unlock()
		return asJSON(t, f.host.common["links"])
	}
	for _, item := range file.Link {
		before := links()
		params := map[string]any{"scope": "common"}
		for key, value := range item.Params {
			params[key] = value
		}
		got := refusalOf(f.finish("core.settings.link", params))
		if !reflect.DeepEqual(got, item.Error) {
			t.Fatalf("%s: the link answered %+v, want %+v", item.Name, got, item.Error)
		}
		want := before
		if item.Error == nil {
			want = asJSON(t, item.Links)
		}
		if got := links(); !reflect.DeepEqual(got, want) {
			t.Fatalf("%s: the common links are %v, want %v", item.Name, got, want)
		}
	}
}

// contract: settings-tab.undo.only-in-front
func TestEachSharedUndoCaseShowsTheToastOnlyWhileTheTabIsInFront(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	for _, item := range file.Undo {
		switch item.Tab {
		case "closed":
			f.run("core.settings.close", map[string]any{})
		case "behind":
			f.run("core.settings.open", map[string]any{})
			f.run("core.projects.browse", map[string]any{})
		case "front":
			f.run("core.settings.open", map[string]any{})
		default:
			t.Fatalf("%s: unknown tab state %s", item.Name, item.Tab)
		}
		f.run("core.settings.change", map[string]any{"key": "dim", "value": item.Value, "scope": "common"})
		f.run("core.settings.open", map[string]any{})
		var want any
		if item.Undo != nil {
			want = asJSON(t, item.Undo)
		}
		if got := f.settingsTabStatus()["undo"]; !reflect.DeepEqual(got, want) {
			t.Fatalf("%s: the status reports the toast %v, want %v", item.Name, got, want)
		}
	}
}

// contract: settings-tab.commands.need-the-tab
func TestEachSharedClosedCaseRefusesTheCommandOfAClosedTab(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	for _, item := range file.Closed {
		got := refusalOf(f.finish(item.Command, item.Params))
		if !reflect.DeepEqual(got, item.Error) {
			t.Fatalf("%s: %s answered %+v, want %+v", item.Name, item.Command, got, item.Error)
		}
		if status := f.settingsTabStatus(); status != nil {
			t.Fatalf("%s: the status of the closed tab is %v, want null", item.Name, status)
		}
	}
}

// contract: settings-tab.status.reports-the-tab-behind
func TestEachSharedBehindCaseRunsTheCommandAndTheStatusReportsIt(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	f.run("core.settings.open", map[string]any{})
	f.run("core.projects.browse", map[string]any{})
	for _, item := range file.Behind {
		if err := f.finish(item.Command, item.Params); err != nil {
			t.Fatalf("%s: %s answered %v", item.Name, item.Command, err)
		}
		status := f.settingsTabStatus()
		if status == nil {
			t.Fatalf("%s: the status of the tab behind the home is null", item.Name)
		}
		if got := status[item.Member]; !reflect.DeepEqual(got, asJSON(t, item.Value)) {
			t.Fatalf("%s: the status reports %s %v, want %v", item.Name, item.Member, got, item.Value)
		}
	}
}

// contract: settings-tab.undo.follows-the-shown-values
func TestEachSharedToastsCaseShowsTheToastOfAChangeByAnyCommand(t *testing.T) {
	file := readSettingsTabCommandCases(t)
	f := commandCasesShell(t, file)
	f.run("core.settings.open", map[string]any{})
	for _, item := range file.Toasts {
		if err := f.finish(item.Command, item.Params); err != nil {
			t.Fatalf("%s: %s answered %v", item.Name, item.Command, err)
		}
		if got := f.settingsTabStatus()["undo"]; !reflect.DeepEqual(got, asJSON(t, item.Undo)) {
			t.Fatalf("%s: the status reports the toast %v, want %v", item.Name, got, item.Undo)
		}
	}
}
