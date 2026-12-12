// core.session.secrets adds secret settings of their consumer to the environment of a deferred session that another surface owns
// (docs/spec/plugins.md#owned-sessions, docs/spec/settings.md#secret-settings, docs/spec/persistent-services.md#owned-session-messages).
// The shared cases of docs/spec/cases/session-secrets.json, the workbench case session.secrets.refusals-and-env, give the refusals in the
// order of the form, the session and each setting before any keychain read and any sidecar request, the keychain reads, and the one env
// message under the owner surface; no record or status of the window holds a value.
package workbench_test

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"sync"
	"testing"
)

// secretsCaseFile is the shared case file of core.session.secrets.
type secretsCaseFile struct {
	Description string `json:"description"`
	Settings    []struct {
		Key      string `json:"key"`
		Kind     string `json:"kind"`
		Consumer string `json:"consumer"`
	} `json:"settings"`
	Keychain map[string]json.RawMessage `json:"keychain"`
	// Accounts are the account records of keys, and AccountKeys the answer of accountKeyGet for each keys/account/<id>.
	Accounts []struct {
		ID       string  `json:"id"`
		Kind     string  `json:"kind"`
		Provider *string `json:"provider"`
	} `json:"accounts"`
	AccountKeys map[string]json.RawMessage `json:"accountKeys"`
	Cases       []secretsCase              `json:"cases"`
}

// secretsCase is one request of core.session.secrets and its answer.
type secretsCase struct {
	Name    string              `json:"name"`
	Caller  string              `json:"caller"`
	Started bool                `json:"started"`
	Params  json.RawMessage     `json:"params"`
	Error   *string             `json:"error"`
	Reads   []string            `json:"reads"`
	Env     []map[string]string `json:"env"`
}

// readSecretsCases reads the shared case file and refuses a member that this reader does not know.
func readSecretsCases(t *testing.T) secretsCaseFile {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/session-secrets.json")
	if err != nil {
		t.Fatal(err)
	}
	var file secretsCaseFile
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	return file
}

// secretsKeychain records each keychain read by its setting.
type secretsKeychain struct {
	mu    sync.Mutex
	reads []string
}

func (k *secretsKeychain) read() []string {
	k.mu.Lock()
	defer k.mu.Unlock()
	return append([]string{}, k.reads...)
}

// secretsCallers are the surfaces of the callers of the cases: tab-owner of term, which opens the sessions, and tab-keys of keys.
var secretsCallers = map[string]string{"owner": "tab-owner", "consumer": "tab-keys"}

// secretsPluginsOf returns the installed plugins of the cases: term, whose sessions the owner tab-owner opens, and keys, whose settings are
// the settings of the case file.
func secretsPluginsOf(t *testing.T, file secretsCaseFile) string {
	t.Helper()
	items := make([]map[string]any, 0, len(file.Settings))
	for _, setting := range file.Settings {
		item := map[string]any{"component": "Text", "label": setting.Key, "key": setting.Key, "kind": setting.Kind}
		if setting.Kind == "secret" {
			item["consumer"] = setting.Consumer
		} else {
			item["default"], item["maxLength"] = "x", 8
		}
		items = append(items, item)
	}
	sections, err := json.Marshal([]map[string]any{{"id": "main", "label": "Main", "description": "Sample page.",
		"sections": []map[string]any{{"id": "s", "label": "S", "items": items}}}})
	if err != nil {
		t.Fatal(err)
	}
	return `{"plugins": [
	{"id": "term", "package": "@scope/plugin-term", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "term", "name": "Term", "description": "term", "mark": "t", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}, "params": {"type": "object", "properties": {"session": {"type": "string"}}}},
		"dependencies": {"` + sessionSidecar + `": "1.0.0"}, "sessions": true}},
	{"id": "keys", "package": "@scope/plugin-keys", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "keys", "name": "Keys", "description": "keys", "mark": "k", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}},
		"programs": {"account": {"program": "plugin:bin/account.mjs", "args": [{"pattern": "[a-z-]+"}, {"pattern": "/.+"}]}},
		"data": {"accounts": {"schema": {"type": "array"}, "default": [], "scope": "plugin"}},
		"accounts": {"kinds": [{"value": "claude", "label": "Claude Code"}], "programs": {"status": "account", "login": "account", "logout": "account"},
			"providers": [{"id": "mesh-claude", "label": "Mesh Claude", "interface": "claude", "base": "https://gateway.example"},
				{"id": "mesh-codex", "label": "Mesh Codex", "interface": "claude", "base": "https://gateway.example"}]},
		"settings": ` + string(sections) + `}}
]}`
}

// secretsShell is a window with the owner tab tab-owner of term and the consumer tab tab-keys of keys, whose keychain answers secretGet
// with the entries of the case file. tab-owner opens ses-plain, a session that starts at once, and ses-1, a deferred session with the env
// API_TOKEN of its open.
func secretsShell(t *testing.T, file secretsCaseFile) (*tabShell, *ownedHost, *storedHost, *secretsKeychain) {
	t.Helper()
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		if op == "open" {
			session := "ses-plain"
			if body["deferred"] == true {
				session = "ses-1"
			}
			return map[string]any{"session": session, "creation": body["session"].(map[string]any)["creation"]}
		}
		return map[string]any{"session": body["session"]}
	}}
	keychain := &secretsKeychain{}
	extra := owned.table()
	extra["secretGet"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var call map[string]string
		if err := json.Unmarshal(argument, &call); err != nil {
			return nil, err
		}
		setting := call["plugin"] + "." + call["key"]
		keychain.mu.Lock()
		keychain.reads = append(keychain.reads, setting)
		keychain.mu.Unlock()
		entry, held := file.Keychain[setting]
		if !held {
			return map[string]any{"found": false, "value": ""}, nil
		}
		var answer map[string]any
		if err := json.Unmarshal(entry, &answer); err != nil {
			return nil, err
		}
		if failure, failed := answer["error"].(string); failed {
			return nil, errors.New(failure)
		}
		return answer, nil
	}
	// accountKeyGet answers the account keys of the case file, and its reads are recorded as keys/account/<id>.
	extra["accountKeyGet"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var call map[string]string
		if err := json.Unmarshal(argument, &call); err != nil {
			return nil, err
		}
		item := call["plugin"] + "/account/" + call["id"]
		keychain.mu.Lock()
		keychain.reads = append(keychain.reads, item)
		keychain.mu.Unlock()
		entry, held := file.AccountKeys[item]
		if !held {
			return map[string]any{"found": false, "value": ""}, nil
		}
		var answer map[string]any
		if err := json.Unmarshal(entry, &answer); err != nil {
			return nil, err
		}
		return answer, nil
	}
	records := make([]map[string]any, 0, len(file.Accounts))
	for _, account := range file.Accounts {
		record := map[string]any{"id": account.ID, "kind": account.Kind}
		if account.Provider != nil {
			record["models"] = []any{}
		}
		records = append(records, record)
	}
	stored := &storedHost{installed: secretsPluginsOf(t, file), extra: extra,
		pluginData: map[string]map[string]any{"keys": {"accounts": map[string]any{"format": 1, "value": records}}},
		projects:   []map[string]any{gridProject(oneCard(tab("tab-owner", "term"), tab("tab-keys", "keys")))}}
	f := newTabShell(t, stored)
	f.open(t)
	for _, params := range []string{plainOpenParams, `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"env":[{"name":"API_TOKEN","value":"open-value"}],"deferred":true}`} {
		if _, err := runOn(t, f, "core.session.open", "tab-owner", params); err != nil {
			t.Fatalf("core.session.open: %v", err)
		}
	}
	return f, owned, stored, keychain
}

// contract: session.secrets.refusals-and-env
func TestEachSessionSecretsCaseGivesItsAnswer(t *testing.T) {
	file := readSecretsCases(t)
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			f, owned, stored, keychain := secretsShell(t, file)
			if kase.Started {
				if _, err := runOn(t, f, "core.session.start", "tab-owner", `{"session":"ses-1"}`); err != nil {
					t.Fatalf("core.session.start: %v", err)
				}
			}
			surface, known := secretsCallers[kase.Caller]
			if !known {
				t.Fatalf("unknown caller %q", kase.Caller)
			}
			before := len(owned.sent())
			value, err := runOn(t, f, "core.session.secrets", surface, string(kase.Params))
			if kase.Error != nil {
				if err == nil || err.Error() != *kase.Error {
					t.Fatalf("core.session.secrets %s from %s: error = %v, want %q", kase.Params, surface, err, *kase.Error)
				}
			} else {
				if err != nil {
					t.Fatalf("core.session.secrets %s: %v", kase.Params, err)
				}
				equal(t, value, map[string]any{})
			}
			equal(t, keychain.read(), append([]string{}, kase.Reads...))
			sent := owned.sent()[before:]
			if kase.Env == nil {
				equal(t, len(sent), 0)
				return
			}
			equal(t, len(sent), 1)
			equal(t, sent[0].surface, "tab-owner")
			env := make([]any, 0, len(kase.Env))
			for _, variable := range kase.Env {
				env = append(env, map[string]any{"name": variable["name"], "value": variable["value"]})
			}
			equal(t, sent[0].body, map[string]any{"operation": "env", "session": "ses-1", "env": env})
			// No log record and no status of the window holds a value that the window sent.
			f.settle()
			records, err := json.Marshal(stored.batches)
			if err != nil {
				t.Fatal(err)
			}
			sessions, err := f.shell.Registry().Read("core.sessions")
			if err != nil {
				t.Fatal(err)
			}
			status, err := json.Marshal(sessions)
			if err != nil {
				t.Fatal(err)
			}
			for _, variable := range kase.Env {
				if strings.Contains(string(records), variable["value"]) || strings.Contains(string(status), variable["value"]) {
					t.Fatalf("a log record or core.sessions holds the value of %s", variable["name"])
				}
			}
		})
	}
}

// The params schema of the declaration refuses the shape of secrets with the texts of every registry, before the command runs.
func TestSessionSecretsRefusesTheShapeOfItsDeclaration(t *testing.T) {
	f, owned, _, keychain := secretsShell(t, readSecretsCases(t))
	before := len(owned.sent())
	for _, c := range []struct{ params, refusal string }{
		{`{"session":"ses-missing"}`, "command core.session.secrets: parameter secrets is required"},
		{`{"session":"ses-missing","secrets":{"name":"A"}}`, "invalid params for core.session.secrets"},
		{`{"session":"ses-missing","secrets":[null]}`, "invalid params for core.session.secrets"},
		{`{"session":"ses-missing","secrets":[{"name":"A","key":"token"}]}`, "invalid params for core.session.secrets"},
		{`{"session":"ses-missing","secrets":[{"name":"A","plugin":"keys","account":7}]}`, "invalid params for core.session.secrets"},
	} {
		if _, err := runOn(t, f, "core.session.secrets", "tab-keys", c.params); err == nil || err.Error() != c.refusal {
			t.Fatalf("core.session.secrets %s: error = %v, want %q", c.params, err, c.refusal)
		}
	}
	equal(t, len(keychain.read()), 0)
	equal(t, len(owned.sent()), before)
}
