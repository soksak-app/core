package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The accounts of a plugin and the group Accounts of its settings page (docs/spec/plugins.md#accounts), as
// packages/workbench/test/accounts.test.mjs and settings-accounts.test.mjs check them for the web workbench.

// accountsFolder is the folder of the homes of the plugin agents in the shared root (docs/spec/plugins.md#account-homes).
const accountsFolder = "/Users/person/Library/Application Support/soksak/accounts/agents"

const accountsDocument = `{"plugins":[
	{"id":"agents","package":"agents","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"agents","name":"에이전트","description":"에이전트 정의.",
		"sections":[{"id":"agents.list","name":"목록","composition":{"kind":"view","page":"l.html"},"height":"fill"}],
		"programs":{"account-status":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-login":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-logout":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]}},
		"data":{"accounts":{"schema":{"type":"array"},"default":[],"scope":"plugin"}},
		"accounts":{"kinds":[{"value":"claude","label":"Claude Code"},{"value":"codex","label":"Codex"}],
			"programs":{"status":"account-status","login":"account-login","logout":"account-logout"}}}}]}`

// accountsHost answers the account calls of a test: each accountRun takes the next of runs, and a run whose reply is held waits
// until accountRunCancel of its run. accountHomeCreate refuses an identifier of refused with its text, as the host refuses a home
// of another kind.
type accountsHost struct {
	mu        sync.Mutex
	refused   map[string]string
	runs      []accountAnswer
	sent      []map[string]any
	read      []string
	homes     []string
	cancel    chan struct{}
	cancelled []string
}

// accountAnswer is the reply of a run: its exit code, output and error output, or held for a run that ends only by its cancel.
type accountAnswer struct {
	code           int
	stdout, stderr string
	held           bool
}

func (h *accountsHost) calls() map[string]workbench.HostCall {
	return map[string]workbench.HostCall{
		"accountHomes": func(_ context.Context, argument json.RawMessage) (any, error) {
			h.mu.Lock()
			defer h.mu.Unlock()
			h.read = append(h.read, string(argument))
			return map[string]any{"folder": accountsFolder}, nil
		},
		"accountHomeCreate": func(_ context.Context, argument json.RawMessage) (any, error) {
			h.mu.Lock()
			defer h.mu.Unlock()
			h.homes = append(h.homes, string(argument))
			var request struct{ ID string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			if refusal, ok := h.refused[request.ID]; ok {
				return nil, errors.New(refusal)
			}
			return nil, nil
		},
		"accountRun": func(_ context.Context, argument json.RawMessage) (any, error) {
			h.mu.Lock()
			var request map[string]any
			if err := json.Unmarshal(argument, &request); err != nil {
				h.mu.Unlock()
				return nil, err
			}
			h.sent = append(h.sent, request)
			if len(h.runs) == 0 {
				h.mu.Unlock()
				return nil, errors.New("the test has no answer of accountRun")
			}
			answer := h.runs[0]
			h.runs = h.runs[1:]
			cancel := h.cancel
			h.mu.Unlock()
			if answer.held {
				<-cancel
				return nil, nil
			}
			return map[string]any{"code": answer.code, "stdout": answer.stdout, "stderr": answer.stderr,
				"truncated": map[string]any{"stdout": false, "stderr": false}}, nil
		},
		"accountRunCancel": func(_ context.Context, argument json.RawMessage) (any, error) {
			h.mu.Lock()
			defer h.mu.Unlock()
			h.cancelled = append(h.cancelled, string(argument))
			close(h.cancel)
			return nil, nil
		},
	}
}

const (
	loggedIn  = `{"login":true,"source":null,"until":"2026-12-01T09:00:00+09:00","usage":[{"label":"5시간","used":42,"resets":"2026-11-26T15:00:00+09:00"}]}`
	loggedOut = `{"login":false,"source":null,"until":null,"usage":[]}`
)

func accountsShell(t *testing.T, host *accountsHost, records []map[string]any) *shellFixture {
	t.Helper()
	stored := acme()
	stored.installed = accountsDocument
	stored.extra = host.calls()
	stored.pluginData = map[string]map[string]any{"agents": {"accounts": map[string]any{"format": 1, "value": records}}}
	return newShell(t, stored)
}

// accountsStatus is the value of core.accounts.
type accountsStatus struct {
	Plugin   string `json:"plugin"`
	Accounts []struct {
		ID, Kind string
		Login    *bool
		Until    *string
		Usage    []map[string]any
		Running  bool
		Error    *string
	} `json:"accounts"`
}

// accounts returns the entry of the one shown plugin of core.accounts.
func (f *shellFixture) accounts() *accountsStatus {
	f.t.Helper()
	text := f.status("core.accounts")
	var status struct {
		Plugins []accountsStatus `json:"plugins"`
	}
	if err := json.Unmarshal([]byte(text), &status); err != nil {
		f.t.Fatal(err)
	}
	if len(status.Plugins) != 1 {
		f.t.Fatalf("core.accounts holds %d entries, want one: %s", len(status.Plugins), text)
	}
	return &status.Plugins[0]
}

// accountControl is a control of the settings card as core.settings-tab reports it.
type accountControl struct {
	Label    string
	Value    *string
	Disabled bool
	Command  *struct {
		Name   string
		Params map[string]any
	}
}

func (f *shellFixture) control(name string) []accountControl {
	var found []accountControl
	for _, control := range f.modal().Controls {
		if control.Name == name {
			item := accountControl{Label: control.Label, Value: control.Value, Disabled: control.Disabled}
			if control.Command != nil {
				item.Command = &struct {
					Name   string
					Params map[string]any
				}{control.Command.Name, control.Command.Params}
			}
			found = append(found, item)
		}
	}
	return found
}

func TestThePluginPageReadsTheAccountsAndDrawsTheirRows(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}, {code: 1, stderr: "codex: command not found\n"}, {stdout: "not json"}, {stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}, {"id": "personal", "kind": "codex"}})
	if f.status("core.accounts") != "null" {
		t.Fatalf("core.accounts before a page shows: %s", f.status("core.accounts"))
	}
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	if records := f.shownRecords(); len(records) != 1 || records[0] != (shownRecord{"settings agents", "account personal: account-status exited with 1: codex: command not found"}) {
		t.Fatalf("the failed status run shows %+v", records)
	}
	f.settle()
	if len(host.sent) != 2 || host.sent[0]["name"] != "account-status" ||
		!reflect.DeepEqual(host.sent[0]["args"], []any{"claude", accountsFolder + "/work"}) || host.sent[0]["run"] != float64(1) {
		t.Fatalf("the page sent %v", host.sent)
	}
	// The accounts stand in the order of their records, which is the order in which they were added.
	status := f.accounts()
	if status.Plugin != "agents" || len(status.Accounts) != 2 || status.Accounts[0].ID != "work" || status.Accounts[0].Login == nil || !*status.Accounts[0].Login ||
		status.Accounts[1].ID != "personal" || status.Accounts[1].Login != nil {
		t.Fatalf("core.accounts %+v", status)
	}
	rows := f.control("core.settings-tab.account")
	if len(rows) != 2 || rows[0].Label != "work claude 로그인됨"+localInstant("2026-12-01T09:00:00+09:00")+"까지5시간 42% · "+localInstant("2026-11-26T15:00:00+09:00")+" 초기화로그아웃work 계정 제거" ||
		rows[1].Label != "personal codex -account personal: account-status exited with 1: codex: command not foundpersonal 계정 제거" {
		t.Fatalf("rows %q", []string{rows[0].Label, rows[1].Label})
	}
	// An account has no rename: its identifier is its name.
	for _, name := range []string{"core.settings-tab.account-edit", "core.settings-tab.account-edit-name", "core.settings-tab.account-save", "core.settings-tab.account-edit-cancel", "core.settings-tab.account-name"} {
		if len(f.control(name)) != 0 {
			t.Fatalf("the page draws %s", name)
		}
	}
	if err := f.finish("core.settings-tab.account-edit", map[string]any{"plugin": "agents", "id": "work"}); err == nil {
		t.Fatal("core.settings-tab.account-edit ran")
	}
	if logout := f.control("core.settings-tab.account-logout"); len(logout) != 1 ||
		!reflect.DeepEqual(logout[0].Command.Params, map[string]any{"plugin": "agents", "id": "work"}) {
		t.Fatalf("logout %+v", logout)
	}
	if add := f.control("core.settings-tab.account-add"); len(add) != 1 ||
		!reflect.DeepEqual(add[0].Command.Params, map[string]any{"plugin": "agents", "id": "", "kind": "claude"}) {
		t.Fatalf("add %+v", add)
	}
	if field := f.control("core.settings-tab.account-id"); len(field) != 1 || field[0].Label != "새 계정 식별자" {
		t.Fatalf("the identifier field %+v", field)
	}
	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "new_1"})
	f.run("core.settings-tab.account-kind", map[string]any{"plugin": "agents", "kind": "codex"})
	if add := f.control("core.settings-tab.account-add"); !reflect.DeepEqual(add[0].Command.Params, map[string]any{"plugin": "agents", "id": "new_1", "kind": "codex"}) {
		t.Fatalf("add after the fields %+v", add[0].Command.Params)
	}
	if err := f.finish("core.settings-tab.account-kind", map[string]any{"plugin": "agents", "kind": "gemini"}); err == nil || !strings.Contains(err.Error(), "account kind gemini is not declared by agents") {
		t.Fatalf("an undeclared kind answered %v", err)
	}
	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": ""})
	f.audit()

	f.shell.Event("window-active", nil)
	if records := f.shownRecords(); len(records) != 1 || records[0] != (shownRecord{"settings agents", "account work: account-status printed no JSON"}) {
		t.Fatalf("the second failed status run shows %+v", records)
	}
	f.settle()
	if status := f.accounts(); !*status.Accounts[0].Login || status.Accounts[1].Login == nil || *status.Accounts[1].Login {
		t.Fatalf("core.accounts after window-active %+v", status)
	}
	f.run("core.settings-tab.plugin", map[string]any{"plugin": nil})
	if f.status("core.accounts") != "null" {
		t.Fatal("core.accounts of the plugin list")
	}
	if err := f.finish("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "a"}); err == nil || !strings.Contains(err.Error(), "no page of a plugin with accounts shows") {
		t.Fatalf("a field command of the list answered %v", err)
	}
}

func TestTheNewAccountIdentifierShowsTheErrorOfAnIdentifierOutsideTheFormOrHeldByAnAccount(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	f.settle()
	var records []shownRecord
	for _, entered := range []struct{ id, text string }{{"Bad", "소문자, 숫자, _ - 만 쓸 수 있다."}, {"a b", "소문자, 숫자, _ - 만 쓸 수 있다."}, {"work", "이미 있는 식별자다."}, {"new_1", ""}, {"", ""}} {
		// The error line is recorded through the error display, so the run is read with its records.
		var ran error
		f.shell.Registry().RunLater("core.settings-tab.account-id", json.RawMessage(`{"plugin":"agents","id":"`+entered.id+`"}`), func(_ any, err error) { ran = err })
		records = append(records, f.shownRecords()...)
		if ran != nil {
			t.Fatalf("core.settings-tab.account-id %q answered %v", entered.id, ran)
		}
		add := f.control("core.settings-tab.account-add")
		if len(add) != 1 || add[0].Command.Params["id"] != entered.id || add[0].Disabled != (entered.id == "" || entered.text != "") {
			t.Fatalf("add for %q: %+v", entered.id, add)
		}
		line, shown := exposedNode(f.tester.ElementTree(), "core.settings-tab.text-error", "account-id:agents")
		if entered.text == "" {
			if shown {
				t.Fatalf("the identifier %q shows the error line %+v", entered.id, line)
			}
			continue
		}
		// The line shows its message as its text; its accessible name is no message, because only a listbox row takes a label
		// (docs/spec/host-parity.md#components-from-one-spec).
		if !shown || line.Text != entered.text {
			t.Fatalf("the identifier %q shows the error line %+v, want %s", entered.id, line, entered.text)
		}
	}
	if !slices.Contains(records, shownRecord{"settings account-id:agents", "소문자, 숫자, _ - 만 쓸 수 있다."}) ||
		!slices.Contains(records, shownRecord{"settings account-id:agents", "이미 있는 식별자다."}) {
		t.Fatalf("the error display recorded %+v", records)
	}
}

func TestAnAccountIsAddedLoggedInCancelledLoggedOutAndRemoved(t *testing.T) {
	host := &accountsHost{refused: map[string]string{"work": "the home of account work holds an account of kind codex"}, cancel: make(chan struct{}),
		runs: []accountAnswer{{stdout: loggedOut}, {stdout: loggedOut}, {held: true}, {}, {stdout: loggedIn}, {}, {stdout: loggedOut}, {}}}
	f := accountsShell(t, host, []map[string]any{})
	// The home of an identifier that another application added with another kind refuses the add with that kind.
	if err := f.finish("core.accounts.add", map[string]any{"plugin": "agents", "id": "work", "kind": "claude"}); err == nil ||
		err.Error() != "the home of account work holds an account of kind codex" {
		t.Fatalf("an add of the identifier of a home of another kind answered %v", err)
	}
	if answer := f.answerText("core.accounts.add", map[string]any{"plugin": "agents", "id": "personal", "kind": "claude"}); answer != `{"id":"personal"}` {
		t.Fatalf("add answered %s", answer)
	}
	if !slices.Equal(host.homes, []string{`{"id":"work","kind":"claude","plugin":"agents"}`, `{"id":"personal","kind":"claude","plugin":"agents"}`}) {
		t.Fatalf("homes %q", host.homes)
	}
	// The first run of the plugin reads the folder of the homes in the shared root with the records, so the host moves their homes of
	// an earlier version, and the program runs in the home of the shared root that every application names for the account.
	f.settle()
	if !slices.Equal(host.read, []string{`{"accounts":[{"id":"personal","kind":"claude"}],"plugin":"agents"}`}) ||
		!reflect.DeepEqual(host.sent[0]["args"], []any{"claude", accountsFolder + "/personal"}) {
		t.Fatalf("read %q, sent %v", host.read, host.sent[0]["args"])
	}
	stored := f.host.pluginData["agents"]["accounts"]
	encoded, err := json.Marshal(stored)
	if err != nil {
		t.Fatal(err)
	}
	var got any
	if err := json.Unmarshal(encoded, &got); err != nil {
		t.Fatal(err)
	}
	want := map[string]any{"format": float64(1), "value": []any{map[string]any{"id": "personal", "kind": "claude"}}}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("stored %s", encoded)
	}

	// The page shows the status of the account, which its showing reads again.
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	// The login holds its run until its cancel, so the steps below run without settling the pending calls.
	var login error
	answered := false
	f.shell.Registry().RunLater("core.accounts.login", json.RawMessage(`{"plugin":"agents","id":"personal"}`), func(_ any, err error) { answered, login = true, err })
	for _, name := range []string{"core.accounts.login", "core.accounts.logout", "core.accounts.remove"} {
		var refused error
		f.shell.Registry().RunLater(name, json.RawMessage(`{"plugin":"agents","id":"personal"}`), func(_ any, err error) { refused = err })
		if refused == nil || refused.Error() != "the login of account personal is running" {
			t.Fatalf("%s while the login runs answered %v", name, refused)
		}
	}
	if answered {
		t.Fatal("the login answered before it ended")
	}
	// A frame drawn while the login runs shows its Cancel button; the frame does not wait for the pending calls.
	f.tester.Frame()
	if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.account-login-cancel", ""); !ok {
		t.Fatal("the running login has no 취소 button")
	}
	if cancel := f.control("core.settings-tab.account-login-cancel"); len(cancel) != 1 ||
		!reflect.DeepEqual(cancel[0].Command.Params, map[string]any{"plugin": "agents", "id": "personal"}) {
		t.Fatalf("cancel %+v", cancel)
	}
	f.shell.Registry().RunLater("core.accounts.login-cancel", json.RawMessage(`{"plugin":"agents","id":"personal"}`), func(any, error) {})
	f.settle()
	if !answered || login != nil {
		t.Fatalf("the cancelled login answered %v, %v", answered, login)
	}
	// The add and the page read the status of the account in runs 1 and 2, so the login is run 3.
	if !slices.Equal(host.cancelled, []string{`{"plugin":"agents","run":3}`}) {
		t.Fatalf("cancelled %q", host.cancelled)
	}
	f.run("core.accounts.login", map[string]any{"plugin": "agents", "id": "personal"})
	f.settle()
	if status := f.accounts(); status.Accounts[0].Login == nil || !*status.Accounts[0].Login {
		t.Fatalf("the finished login read no status: %+v", status)
	}
	f.run("core.accounts.logout", map[string]any{"plugin": "agents", "id": "personal"})
	f.settle()
	if status := f.accounts(); status.Accounts[0].Login == nil || *status.Accounts[0].Login {
		t.Fatalf("the logout read no status: %+v", status)
	}
	// A removal runs the logout in the home and removes the record; the home stays, because another application may use it, so the host
	// has no call that removes a home.
	f.run("core.accounts.remove", map[string]any{"plugin": "agents", "id": "personal"})
	f.settle()
	if last := host.sent[len(host.sent)-1]; last["name"] != "account-logout" || !reflect.DeepEqual(last["args"], []any{"claude", accountsFolder + "/personal"}) {
		t.Fatalf("the removal ran %v", last)
	}
	if records := f.host.pluginData["agents"]["accounts"]; !strings.Contains(mustJSON(t, records), `"value":[]`) {
		t.Fatalf("the removal stored %s", mustJSON(t, records))
	}
	if len(host.runs) != 0 {
		t.Fatalf("%d runs were not sent", len(host.runs))
	}
}

func TestTheAccountCommandsRefuseWhatTheContractRefuses(t *testing.T) {
	host := &accountsHost{}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	for _, refusal := range []struct {
		name   string
		params map[string]any
		text   string
	}{
		{"core.accounts.add", map[string]any{"plugin": "acme", "id": "a", "kind": "claude"}, "plugin acme declares no accounts"},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "", "kind": "claude"}, "소문자, 숫자, _ - 만 쓸 수 있다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": strings.Repeat("a", 41), "kind": "claude"}, "소문자, 숫자, _ - 만 쓸 수 있다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "Work", "kind": "claude"}, "소문자, 숫자, _ - 만 쓸 수 있다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "업무", "kind": "claude"}, "소문자, 숫자, _ - 만 쓸 수 있다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "a b", "kind": "claude"}, "소문자, 숫자, _ - 만 쓸 수 있다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "work", "kind": "claude"}, "이미 있는 식별자다."},
		{"core.accounts.add", map[string]any{"plugin": "agents", "id": "a", "kind": "gemini"}, "account kind gemini is not declared by agents"},
		{"core.accounts.remove", map[string]any{"plugin": "agents", "id": "other"}, "account other is not defined"},
		{"core.accounts.login-cancel", map[string]any{"plugin": "agents", "id": "work"}, "no login of account work is running"},
	} {
		if err := f.finish(refusal.name, refusal.params); err == nil || err.Error() != refusal.text {
			t.Errorf("%s %v answered %v, want %s", refusal.name, refusal.params, err, refusal.text)
		}
	}
	if err := f.finish("core.accounts.rename", map[string]any{"plugin": "agents", "id": "work", "name": "x"}); err == nil {
		t.Error("core.accounts.rename ran")
	}
	for _, records := range []struct {
		value  any
		reason string
	}{
		{[]any{map[string]any{"id": "work"}}, "record 0 must be {id, kind}"},
		{[]any{map[string]any{"id": "work", "name": "업무", "kind": "claude"}}, "record 0 must be {id, kind}"},
		{[]any{map[string]any{"id": "Work", "kind": "claude"}}, `record 0 id "Work" is not an account identifier`},
		{[]any{map[string]any{"id": strings.Repeat("a", 41), "kind": "claude"}}, `record 0 id "` + strings.Repeat("a", 41) + `" is not an account identifier`},
		{[]any{map[string]any{"id": "work", "kind": "gemini"}}, `record 0 kind "gemini" is not declared`},
		{[]any{map[string]any{"id": "work", "kind": "claude"}, map[string]any{"id": "work", "kind": "codex"}}, "id work repeats"},
	} {
		f.host.pluginData["agents"]["accounts"] = map[string]any{"format": 1, "value": records.value}
		f.shell.Event("workspace-changed", nil)
		f.settle()
		if err := f.finish("core.accounts.remove", map[string]any{"plugin": "agents", "id": "work"}); err == nil || err.Error() != "plugin agents data accounts: "+records.reason {
			t.Errorf("records %v answered %v", records.value, err)
		}
	}
	if len(host.sent) != 0 {
		t.Fatalf("a refusal sent %v", host.sent)
	}
}
