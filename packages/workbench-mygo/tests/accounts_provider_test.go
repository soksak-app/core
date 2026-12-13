package workbench_test

import (
	"context"
	"encoding/json"
	"os"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The accounts of a custom provider (docs/spec/plugins.md#custom-providers, docs/spec/plugins.md#model-mapping), as
// packages/workbench/test/accounts.test.mjs checks them for the page: the add with the models of the provider and the key after the
// record, the key state that accountKeyGet reads in place of a status run, the key commands, the rows of the model mapping and their
// error lines, and the drawing of the row from the generated components.

const providersDocument = `{"plugins":[
	{"id":"agents","package":"agents","version":"1.0.0","folder": "/installed/plugin", "manifest":{"maker": "acme", "id":"agents","name":"에이전트","description":"에이전트 정의.",
		"sections":[{"id":"agents.list","name":"목록","composition":{"kind":"view","page":"l.html"},"height":"fill"}],
		"programs":{"account-status":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-login":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]},
			"account-logout":{"program":"plugin:bin/account.mjs","args":[{"pattern":"[a-z]+"},{"pattern":"/.+"}]}},
		"data":{"accounts":{"schema":{"type":"array"},"default":[],"scope":"plugin"}},
		"accounts":{"kinds":[{"value":"claude","label":"Claude Code"},{"value":"codex","label":"Codex"}],
			"programs":{"status":"account-status","login":"account-login","logout":"account-logout"},
			"providers":[
				{"id":"mesh-claude","label":"Mesh Claude","interface":"claude","base":"https://gateway.example","models":[{"alias":"opus","model":"m-opus"},{"alias":"sonnet","model":"m-sonnet"}]},
				{"id":"mesh-codex","label":"Mesh Codex","interface":"codex","base":"https://gateway.example"}]}}}]}`

// fakeKey is the key of the tests, which no record, status or log may hold.
const fakeKey = "fake-key-0000"

// providerHost answers the account calls of accountsHost and the key calls: keys holds the stored key of each account, and calls the
// key calls and the home calls in their order. records reads the stored records when accountKeySet runs.
type providerHost struct {
	accountsHost
	keyMu   sync.Mutex
	keys    map[string]string
	keyLog  []string
	records func() string
	// recordsAtSet is the stored records when each accountKeySet ran.
	recordsAtSet []string
}

func (h *providerHost) log() []string {
	h.keyMu.Lock()
	defer h.keyMu.Unlock()
	return append([]string{}, h.keyLog...)
}

func (h *providerHost) table() map[string]workbench.HostCall {
	calls := h.accountsHost.calls()
	for _, name := range []string{"accountHomeCreate"} {
		base := calls[name]
		calls[name] = func(ctx context.Context, argument json.RawMessage) (any, error) {
			h.keyMu.Lock()
			h.keyLog = append(h.keyLog, name+" "+string(argument))
			h.keyMu.Unlock()
			return base(ctx, argument)
		}
	}
	key := func(argument json.RawMessage) (map[string]any, string) {
		var request map[string]any
		_ = json.Unmarshal(argument, &request) // silent: the test reads a request of the shell, which is JSON.
		plugin, _ := request["plugin"].(string)
		id, _ := request["id"].(string)
		return request, plugin + "/account/" + id
	}
	calls["accountKeySet"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		request, item := key(argument)
		h.keyMu.Lock()
		defer h.keyMu.Unlock()
		h.keyLog = append(h.keyLog, "accountKeySet "+item)
		h.keys[item], _ = request["value"].(string)
		if h.records != nil {
			h.recordsAtSet = append(h.recordsAtSet, h.records())
		}
		return nil, nil
	}
	calls["accountKeyGet"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		_, item := key(argument)
		h.keyMu.Lock()
		defer h.keyMu.Unlock()
		h.keyLog = append(h.keyLog, "accountKeyGet "+item)
		value, found := h.keys[item]
		return map[string]any{"found": found, "value": value}, nil
	}
	calls["accountKeyDelete"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		_, item := key(argument)
		h.keyMu.Lock()
		defer h.keyMu.Unlock()
		h.keyLog = append(h.keyLog, "accountKeyDelete "+item)
		delete(h.keys, item)
		return nil, nil
	}
	return calls
}

func providerShell(t *testing.T, host *providerHost, records []map[string]any) *shellFixture {
	t.Helper()
	if host.keys == nil {
		host.keys = map[string]string{}
	}
	stored := acme()
	stored.installed = providersDocument
	stored.extra = host.table()
	stored.pluginData = map[string]map[string]any{"agents": {"accounts": map[string]any{"format": 1, "value": records}}}
	f := newShell(t, stored)
	host.records = func() string {
		// The key call runs while the shell holds no lock of the stored host, so the records are read under its lock.
		f.host.mu.Lock()
		defer f.host.mu.Unlock()
		text, err := json.Marshal(f.host.pluginData["agents"]["accounts"])
		if err != nil {
			return err.Error()
		}
		return string(text)
	}
	return f
}

// storedAccounts returns the stored records of the agents plugin as JSON.
func (f *shellFixture) storedAccounts() string {
	f.t.Helper()
	f.host.mu.Lock()
	defer f.host.mu.Unlock()
	text, err := json.Marshal(f.host.pluginData["agents"]["accounts"])
	if err != nil {
		f.t.Fatal(err)
	}
	return string(text)
}

// providerStatus is an account of core.accounts with the members of a custom provider.
type providerStatus struct {
	ID       string  `json:"id"`
	Kind     string  `json:"kind"`
	Provider *string `json:"provider"`
	Key      *string `json:"key"`
	Models   []struct {
		Alias string  `json:"alias"`
		Model string  `json:"model"`
		Error *string `json:"error"`
	} `json:"models"`
	Login *bool `json:"login"`
}

// providerAccounts returns the accounts of the agents entry of core.accounts, and the text of the status.
func (f *shellFixture) providerAccounts() ([]providerStatus, string) {
	f.t.Helper()
	text := f.status("core.accounts")
	var status struct {
		Plugins []struct {
			Plugin   string           `json:"plugin"`
			Accounts []providerStatus `json:"accounts"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal([]byte(text), &status); err != nil {
		f.t.Fatal(err)
	}
	if len(status.Plugins) != 1 || status.Plugins[0].Plugin != "agents" {
		f.t.Fatalf("core.accounts %s", text)
	}
	return status.Plugins[0].Accounts, text
}

func (f *shellFixture) showAgents() {
	f.t.Helper()
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
	f.settle()
}

// clickInPane scrolls the settings pane until the element lies inside it, as a person does, and presses it.
func (f *shellFixture) clickInPane(name, item string) {
	f.t.Helper()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		f.t.Fatal("no pane of the settings tab")
	}
	node, _ := exposedNode(f.tester.ElementTree(), name, item)
	for i := 0; i < 20 && node.Bounds.Y+node.Bounds.H > pane.Bounds.Y+pane.Bounds.H; i++ {
		f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, 200)
		f.tester.Frame()
		node, _ = exposedNode(f.tester.ElementTree(), name, item)
	}
	if node.Bounds.Y+node.Bounds.H > pane.Bounds.Y+pane.Bounds.H {
		f.t.Fatalf("%s %s at y %v stays below the pane, which ends at %v", name, item, node.Bounds.Y, pane.Bounds.Y+pane.Bounds.H)
	}
	f.click(name, item)
}

func meshRecord() map[string]any {
	return map[string]any{"id": "mesh", "kind": "mesh-claude", "models": []any{
		map[string]any{"alias": "opus", "model": "m-opus"}, map[string]any{"alias": "sonnet", "model": "m-sonnet"}}}
}

// An add of a provider account appends {id, kind, models} with a copy of the models of the provider, or [] when it has none, and stores
// the entered key with accountKeySet after the record, so the record holds no key; an add without a key stores none, and a key for a
// kind is refused before the home (docs/spec/plugins.md#accounts).
func TestAnAddOfAProviderAccountStoresTheModelsOfItsProviderAndThenItsKey(t *testing.T) {
	host := &providerHost{}
	f := providerShell(t, host, []map[string]any{})
	if err := f.finish("core.accounts.add", map[string]any{"plugin": "agents", "id": "work", "kind": "claude", "key": fakeKey}); err == nil || err.Error() != "account kind claude takes no key" {
		t.Fatalf("a key for a kind answered %v", err)
	}
	if log := host.log(); len(log) != 0 {
		t.Fatalf("the refused add called %q", log)
	}
	if answer := f.answerText("core.accounts.add", map[string]any{"plugin": "agents", "id": "mesh", "kind": "mesh-claude", "key": fakeKey}); answer != `{"id":"mesh"}` {
		t.Fatalf("add answered %s", answer)
	}
	want := `{"format":1,"value":[{"id":"mesh","kind":"mesh-claude","models":[{"alias":"opus","model":"m-opus"},{"alias":"sonnet","model":"m-sonnet"}]}]}`
	if stored := f.storedAccounts(); stored != want {
		t.Fatalf("stored %s, want %s", stored, want)
	}
	if !slices.Equal(host.recordsAtSet, []string{want}) {
		t.Fatalf("the records when accountKeySet ran: %q, want the stored record", host.recordsAtSet)
	}
	if host.keys["agents/account/mesh"] != fakeKey {
		t.Fatalf("the stored keys %v", host.keys)
	}
	if answer := f.answerText("core.accounts.add", map[string]any{"plugin": "agents", "id": "gate", "kind": "mesh-codex"}); answer != `{"id":"gate"}` {
		t.Fatalf("add without a key answered %s", answer)
	}
	if stored := f.storedAccounts(); !strings.Contains(stored, `{"id":"gate","kind":"mesh-codex","models":[]}`) || strings.Contains(stored, fakeKey) {
		t.Fatalf("stored %s", stored)
	}
	// The home of a provider account is of the kind of its provider (docs/spec/plugins.md#custom-providers).
	wantLog := []string{`accountHomeCreate {"id":"mesh","kind":"mesh-claude","plugin":"agents"}`, "accountKeySet agents/account/mesh", "accountKeyGet agents/account/mesh",
		`accountHomeCreate {"id":"gate","kind":"mesh-codex","plugin":"agents"}`, "accountKeyGet agents/account/gate"}
	if log := host.log(); !slices.Equal(log, wantLog) {
		t.Fatalf("the calls %q, want %q", log, wantLog)
	}
	// No account program runs for an account of a custom provider.
	if len(host.sent) != 0 {
		t.Fatalf("the adds ran %v", host.sent)
	}
}

// The page reads the key state of a provider account with accountKeyGet and runs no account program for it; the key commands store and
// delete the key and the state follows them; a remove removes the record and then the key, with no logout program, and the home stays
// in the shared root (docs/spec/plugins.md#custom-providers).
func TestAProviderAccountReadsItsKeyStateAndRunsNoAccountProgram(t *testing.T) {
	host := &providerHost{accountsHost: accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}, keys: map[string]string{"agents/account/mesh": fakeKey}}
	f := providerShell(t, host, []map[string]any{meshRecord(), {"id": "work", "kind": "claude"}})
	f.showAgents()
	if len(host.sent) != 1 || !reflect.DeepEqual(host.sent[0]["args"], []any{"claude", accountsFolder + "/work"}) {
		t.Fatalf("the page ran %v; want the status of work only", host.sent)
	}
	accounts, text := f.providerAccounts()
	if len(accounts) != 2 || accounts[0].Provider == nil || *accounts[0].Provider != "mesh-claude" || accounts[0].Key == nil || *accounts[0].Key != "set" ||
		accounts[0].Login != nil || len(accounts[0].Models) != 2 || accounts[0].Models[0].Alias != "opus" || accounts[0].Models[0].Error != nil {
		t.Fatalf("core.accounts %s", text)
	}
	if accounts[1].Provider != nil || accounts[1].Key != nil || accounts[1].Models != nil || !strings.Contains(text, `"models":null`) {
		t.Fatalf("the account of a kind in core.accounts %s", text)
	}
	if strings.Contains(text, fakeKey) {
		t.Fatalf("core.accounts holds the key: %s", text)
	}
	f.run("core.accounts.key-clear", map[string]any{"plugin": "agents", "id": "mesh"})
	if accounts, _ := f.providerAccounts(); *accounts[0].Key != "unset" {
		t.Fatalf("the key after key-clear is %s", *accounts[0].Key)
	}
	f.run("core.accounts.key-set", map[string]any{"plugin": "agents", "id": "mesh", "value": "fake-key-0001"})
	if accounts, _ := f.providerAccounts(); *accounts[0].Key != "set" || host.keys["agents/account/mesh"] != "fake-key-0001" {
		t.Fatalf("the key after key-set is %s, stored %v", *accounts[0].Key, host.keys)
	}
	for _, refusal := range []struct {
		name   string
		params map[string]any
		text   string
	}{
		{"core.accounts.key-set", map[string]any{"plugin": "agents", "id": "work", "value": fakeKey}, "account work has no key, it logs in"},
		{"core.accounts.key-clear", map[string]any{"plugin": "agents", "id": "work"}, "account work has no key, it logs in"},
		{"core.accounts.key-set", map[string]any{"plugin": "agents", "id": "mesh", "value": ""}, "the key of account mesh is empty"},
		{"core.accounts.key-set", map[string]any{"plugin": "agents", "id": "gone", "value": fakeKey}, "account gone is not defined"},
		{"core.accounts.key-clear", map[string]any{"plugin": "acme", "id": "mesh"}, "plugin acme declares no accounts"},
	} {
		if err := f.finish(refusal.name, refusal.params); err == nil || err.Error() != refusal.text {
			t.Errorf("%s %v answered %v, want %s", refusal.name, refusal.params, err, refusal.text)
		}
	}
	before := len(host.log())
	f.run("core.accounts.remove", map[string]any{"plugin": "agents", "id": "mesh"})
	wantLog := []string{"accountKeyDelete agents/account/mesh"}
	if log := host.log()[before:]; !slices.Equal(log, wantLog) {
		t.Fatalf("the remove called %q, want %q", log, wantLog)
	}
	if stored := f.storedAccounts(); stored != `{"format":1,"value":[{"id":"work","kind":"claude"}]}` {
		t.Fatalf("stored after the remove %s", stored)
	}
	if _, held := host.keys["agents/account/mesh"]; held || len(host.sent) != 1 {
		t.Fatalf("the remove left the key %v or ran %v", host.keys, host.sent)
	}
}

// + appends the empty row, model-set replaces row n, model-remove deletes it; each row shows its error line in core.accounts, the record
// keeps the rows, and an account of a kind and a row that does not exist are refused (docs/spec/plugins.md#model-mapping).
func TestTheModelRowsOfAProviderAccountAreAddedSetAndRemoved(t *testing.T) {
	// The account work of a kind reads its status when the page shows; the accounts of a provider run no program.
	host := &providerHost{accountsHost: accountsHost{runs: []accountAnswer{{stdout: loggedOut}}}}
	f := providerShell(t, host, []map[string]any{meshRecord(), {"id": "work", "kind": "claude"}, {"id": "gate", "kind": "mesh-codex", "models": []any{}}})
	f.showAgents()
	rows := func(id string) []string {
		t.Helper()
		accounts, _ := f.providerAccounts()
		for _, account := range accounts {
			if account.ID != id {
				continue
			}
			var lines []string
			for _, row := range account.Models {
				line := row.Alias + "=" + row.Model
				if row.Error != nil {
					line += " " + *row.Error
				}
				lines = append(lines, line)
			}
			return lines
		}
		t.Fatalf("no account %s", id)
		return nil
	}
	f.run("core.accounts.model-add", map[string]any{"plugin": "agents", "id": "mesh"})
	if got := rows("mesh"); !slices.Equal(got, []string{"opus=m-opus", "sonnet=m-sonnet", "= 별칭을 입력한다."}) {
		t.Fatalf("rows after + %q", got)
	}
	for _, step := range []struct {
		alias, model, want string
	}{
		{"opus", "m-x", "opus=m-x 이미 있는 별칭이다."},
		{"big", "m-x", "big=m-x opus, sonnet, haiku, fast 중 하나다."},
		{"haiku", "", "haiku= 모델을 입력한다."},
		{"haiku", "m-haiku", "haiku=m-haiku"},
	} {
		f.run("core.accounts.model-set", map[string]any{"plugin": "agents", "id": "mesh", "row": 3, "alias": step.alias, "model": step.model})
		if got := rows("mesh"); len(got) != 3 || got[2] != step.want {
			t.Fatalf("rows after model-set %s %s: %q, want row 3 %q", step.alias, step.model, got, step.want)
		}
	}
	f.run("core.accounts.model-remove", map[string]any{"plugin": "agents", "id": "mesh", "row": 1})
	if got := rows("mesh"); !slices.Equal(got, []string{"sonnet=m-sonnet", "haiku=m-haiku"}) {
		t.Fatalf("rows after removing row 1 %q", got)
	}
	// A codex alias is any word, so a claude alias outside the four is no error there.
	f.run("core.accounts.model-add", map[string]any{"plugin": "agents", "id": "gate"})
	f.run("core.accounts.model-set", map[string]any{"plugin": "agents", "id": "gate", "row": 1, "alias": "big", "model": "gpt-x"})
	if got := rows("gate"); !slices.Equal(got, []string{"big=gpt-x"}) {
		t.Fatalf("codex rows %q", got)
	}
	// The record keeps every row, also a row with an error line, so the person can finish it.
	f.run("core.accounts.model-add", map[string]any{"plugin": "agents", "id": "gate"})
	want := `{"format":1,"value":[{"id":"mesh","kind":"mesh-claude","models":[{"alias":"sonnet","model":"m-sonnet"},{"alias":"haiku","model":"m-haiku"}]},` +
		`{"id":"work","kind":"claude"},{"id":"gate","kind":"mesh-codex","models":[{"alias":"big","model":"gpt-x"},{"alias":"","model":""}]}]}`
	if stored := f.storedAccounts(); stored != want {
		t.Fatalf("stored %s, want %s", stored, want)
	}
	for _, refusal := range []struct {
		name   string
		params map[string]any
		text   string
	}{
		{"core.accounts.model-add", map[string]any{"plugin": "agents", "id": "work"}, "account work has no model mapping"},
		{"core.accounts.model-set", map[string]any{"plugin": "agents", "id": "work", "row": 1, "alias": "opus", "model": "m"}, "account work has no model mapping"},
		{"core.accounts.model-remove", map[string]any{"plugin": "agents", "id": "work", "row": 1}, "account work has no model mapping"},
		{"core.accounts.model-set", map[string]any{"plugin": "agents", "id": "mesh", "row": 3, "alias": "opus", "model": "m"}, "account mesh has no models row 3"},
		{"core.accounts.model-remove", map[string]any{"plugin": "agents", "id": "mesh", "row": 0}, "account mesh has no models row 0"},
		{"core.accounts.model-add", map[string]any{"plugin": "agents", "id": "gone"}, "account gone is not defined"},
	} {
		if err := f.finish(refusal.name, refusal.params); err == nil || err.Error() != refusal.text {
			t.Errorf("%s %v answered %v, want %s", refusal.name, refusal.params, err, refusal.text)
		}
	}
	if log := host.log(); slices.ContainsFunc(log, func(call string) bool { return !strings.HasPrefix(call, "accountKeyGet ") }) || len(host.sent) != 1 {
		t.Fatalf("the model commands called %q and ran %v", log, host.sent)
	}
}

// The row of a provider account shows the key badge, the masked key field with the Set and Clear buttons, one line per model row with the alias
// select of the claude aliases, the model field and its remove button, the error line under a row, and the add model button, in place of the login and
// logout buttons; the new account row lists the kinds and then the providers and shows the masked key field while it names a provider
// (docs/spec/plugins.md#accounts).
func TestTheRowOfAProviderAccountDrawsItsKeyAndItsModelRows(t *testing.T) {
	host := &providerHost{keys: map[string]string{"agents/account/mesh": fakeKey}}
	f := providerShell(t, host, []map[string]any{meshRecord(), {"id": "gate", "kind": "mesh-codex", "models": []any{map[string]any{"alias": "fast", "model": "gpt-x"}}}})
	f.showAgents()
	controls := f.modal().Controls
	named := func(name string) []int {
		var at []int
		for index, control := range controls {
			if control.Name == name {
				at = append(at, index)
			}
		}
		return at
	}
	labels := func(name string) []string {
		var found []string
		for _, index := range named(name) {
			found = append(found, controls[index].Label)
		}
		return found
	}
	if got := labels("core.settings-tab.account-state"); !slices.Equal(got, []string{"키 설정됨", "키 없음"}) {
		t.Fatalf("the key badges %q", got)
	}
	if got := labels("core.settings-tab.account-key"); !slices.Equal(got, []string{"mesh API 키", "gate API 키"}) {
		t.Fatalf("the key fields %q", got)
	}
	set, clear := named("core.settings-tab.account-key-set"), named("core.settings-tab.account-key-clear")
	if len(set) != 2 || controls[set[0]].Label != "설정" || !controls[set[0]].Primary || controls[set[0]].Command.Name != "core.accounts.key-set" ||
		!reflect.DeepEqual(controls[set[0]].Command.Params, map[string]any{"plugin": "agents", "id": "mesh"}) {
		t.Fatalf("the set buttons %+v", set)
	}
	if len(clear) != 2 || controls[clear[1]].Label != "지우기" || controls[clear[1]].Command.Name != "core.accounts.key-clear" ||
		!reflect.DeepEqual(controls[clear[1]].Command.Params, map[string]any{"plugin": "agents", "id": "gate"}) {
		t.Fatalf("the clear buttons %+v", clear)
	}
	for _, name := range []string{"core.settings-tab.account-login", "core.settings-tab.account-logout", "core.settings-tab.account-login-cancel"} {
		if len(named(name)) != 0 {
			t.Fatalf("a provider account draws %s", name)
		}
	}
	if got := labels("core.settings-tab.account-remove"); !slices.Equal(got, []string{"mesh 계정 제거", "gate 계정 제거"}) {
		t.Fatalf("the remove buttons %q", got)
	}
	aliases := named("core.settings-tab.account-model-alias")
	if len(aliases) != 3 || !slices.Equal(controls[aliases[0]].Options, []string{"opus", "sonnet", "haiku", "fast"}) || *controls[aliases[0]].Value != "opus" ||
		controls[aliases[2]].Options != nil || *controls[aliases[2]].Value != "fast" {
		t.Fatalf("the alias controls %+v", aliases)
	}
	if command := controls[aliases[1]].Command; command == nil || command.Name != "core.accounts.model-set" ||
		!reflect.DeepEqual(command.Params, map[string]any{"plugin": "agents", "id": "mesh", "row": float64(2), "model": "m-sonnet"}) {
		t.Fatalf("the alias select of row 2 runs %+v", command)
	}
	names := named("core.settings-tab.account-model-name")
	if len(names) != 3 || *controls[names[1]].Value != "m-sonnet" || controls[names[1]].Command.Name != "core.accounts.model-set" ||
		!reflect.DeepEqual(controls[names[1]].Command.Params, map[string]any{"plugin": "agents", "id": "mesh", "row": float64(2), "alias": "sonnet"}) {
		t.Fatalf("the model fields %+v", names)
	}
	if got := labels("core.settings-tab.account-model-remove"); !slices.Equal(got, []string{"1번 줄 제거", "2번 줄 제거", "1번 줄 제거"}) {
		t.Fatalf("the row remove buttons %q", got)
	}
	remove := named("core.settings-tab.account-model-remove")
	if !reflect.DeepEqual(controls[remove[1]].Command.Params, map[string]any{"plugin": "agents", "id": "mesh", "row": float64(2)}) {
		t.Fatalf("the remove button of row 2 runs %+v", controls[remove[1]].Command)
	}
	adds := named("core.settings-tab.account-model-add")
	// The icon is the plus of the add button, so its text holds none (docs/spec/cases/account-model-add.json).
	raw, err := os.ReadFile("../../../docs/spec/cases/account-model-add.json")
	if err != nil {
		t.Fatal(err)
	}
	var add struct {
		Button struct{ Element, Command, Icon, Text string } `json:"button"`
	}
	if err := json.Unmarshal(raw, &add); err != nil {
		t.Fatal(err)
	}
	if len(adds) != 2 || controls[adds[0]].Name != add.Button.Element || controls[adds[0]].Command.Name != add.Button.Command ||
		controls[adds[0]].Label != add.Button.Text || controls[adds[0]].Icon != add.Button.Icon ||
		!reflect.DeepEqual(controls[adds[0]].Command.Params, map[string]any{"plugin": "agents", "id": "mesh"}) {
		t.Fatalf("the + buttons %+v", adds)
	}
	// Each model row is the element core.settings-tab.account-model whose item is its row number from 1.
	var items []string
	for _, node := range exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.account-model") {
		items = append(items, node.Key.(workbench.Exposed).Item)
	}
	if !slices.Equal(items, []string{"1", "2", "1"}) {
		t.Fatalf("the model rows of the frame %q", items)
	}
	if !f.has("core.settings-tab.account-key", "account-key:mesh") {
		t.Fatal("the frame has no key field of mesh")
	}
	// The error line of a row stands under it.
	f.run("core.accounts.model-set", map[string]any{"plugin": "agents", "id": "mesh", "row": 2, "alias": "opus", "model": "m-sonnet"})
	f.tester.Frame()
	if line, shown := exposedNode(f.tester.ElementTree(), "core.settings-tab.text-error", "account-model:mesh:2"); !shown || line.Text != "이미 있는 별칭이다." {
		t.Fatalf("the error line of row 2 %+v", line)
	}
	// The new account row lists the kinds and then the providers, and takes a key only for a provider.
	kinds := named("core.settings-tab.account-kind")
	if len(kinds) != 1 || !slices.Equal(controls[kinds[0]].Options, []string{"claude", "codex", "mesh-claude", "mesh-codex"}) {
		t.Fatalf("the kind select %+v", kinds)
	}
	if len(named("core.settings-tab.account-new-key")) != 0 {
		t.Fatal("the new account row shows a key field for a kind")
	}
	f.run("core.settings-tab.account-kind", map[string]any{"plugin": "agents", "kind": "mesh-codex"})
	f.run("core.settings-tab.account-id", map[string]any{"plugin": "agents", "id": "next"})
	if got := f.control("core.settings-tab.account-new-key"); len(got) != 1 {
		t.Fatalf("the new account row shows no key field for a provider: %+v", got)
	}
	if add := f.control("core.settings-tab.account-add"); !reflect.DeepEqual(add[0].Command.Params, map[string]any{"plugin": "agents", "id": "next", "kind": "mesh-codex"}) {
		t.Fatalf("add %+v", add[0].Command.Params)
	}
	if !f.has("core.settings-tab.account-new-key", "account-new-key:agents") {
		t.Fatal("the frame has no new key field")
	}
	f.audit()
	// The key typed in the new account row is the key of the add of the Add button, and Enter in the key field of an account runs key-set with its text;
	// no status holds a typed key.
	f.clickInPane("core.settings-tab.account-new-key", "account-new-key:agents")
	f.tester.Type("fake-key-0002")
	f.tester.Frame()
	if strings.Contains(f.status("core.settings-tab"), "fake-key-0002") {
		t.Fatal("core.settings-tab holds the typed key")
	}
	f.clickInPane("core.settings-tab.account-add", "account-add")
	if host.keys["agents/account/next"] != "fake-key-0002" {
		t.Fatalf("the add of 추가 stored the keys %v", host.keys)
	}
	if stored := f.storedAccounts(); !strings.Contains(stored, `{"id":"next","kind":"mesh-codex","models":[]}`) || strings.Contains(stored, "fake-key-0002") {
		t.Fatalf("stored %s", stored)
	}
	f.clickInPane("core.settings-tab.account-key", "account-key:gate")
	f.tester.Type("fake-key-0003")
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if host.keys["agents/account/gate"] != "fake-key-0003" {
		t.Fatalf("Enter in the key field of gate stored the keys %v", host.keys)
	}
	if badges := f.control("core.settings-tab.account-state"); len(badges) != 3 || badges[1].Label != "키 설정됨" {
		t.Fatalf("the key badges after the key of gate %+v", badges)
	}
	if _, text := f.providerAccounts(); strings.Contains(text, fakeKey) || strings.Contains(text, "fake-key-000") || strings.Contains(f.status("core.settings-tab"), "fake-key-000") {
		t.Fatal("a status holds a key")
	}
}
