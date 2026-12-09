// core.session.secrets adds secret settings of their consumer to the environment of a deferred session that another surface owns
// (docs/spec/plugins.md#owned-sessions, docs/spec/settings.md#secret-settings, docs/spec/persistent-services.md#owned-session-messages).
// The refusals come in the order of the form, the session and each setting before any keychain read and any sidecar request; the core
// reads each value itself and sends the variables in one env message under the owner surface, and no record of the window holds a value.
// The cases are those of packages/workbench/test/owned-sessions-secrets.test.mjs.
package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"sync"
	"testing"
)

// secretsStoredValue is the stored value of keys.token in the fixture keychain, a fixture text that no record may hold.
const secretsStoredValue = "fixture-stored-value"

// secretsPlugins holds term, whose sessions the owner tab-owner opens, and keys, whose tab tab-keys consumes the secret settings
// keys.token (stored), keys.empty (no stored value) and keys.broken (a keychain failure); keys.other is consumed by term and keys.name is
// no secret setting.
const secretsPlugins = `{"plugins": [
	{"id": "term", "package": "@scope/plugin-term", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "term", "name": "Term", "description": "term", "mark": "t", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}, "params": {"type": "object", "properties": {"session": {"type": "string"}}}},
		"dependencies": {"` + sessionSidecar + `": "1.0.0"}, "sessions": true}},
	{"id": "keys", "package": "@scope/plugin-keys", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "keys", "name": "Keys", "description": "keys", "mark": "k", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}},
		"settings": [{"id": "main", "label": "Main", "description": "Sample page.", "sections": [{"id": "s", "label": "S", "items": [
			{"component": "Text", "label": "토큰", "key": "token", "kind": "secret", "consumer": "keys"},
			{"component": "Text", "label": "빈", "key": "empty", "kind": "secret", "consumer": "keys"},
			{"component": "Text", "label": "고장", "key": "broken", "kind": "secret", "consumer": "keys"},
			{"component": "Text", "label": "남", "key": "other", "kind": "secret", "consumer": "term"},
			{"component": "Text", "label": "이름", "key": "name", "kind": "text", "default": "x", "maxLength": 8}]}]}]}}
]}`

// secretsKeychain records each keychain read by its setting.
type secretsKeychain struct {
	mu    sync.Mutex
	reads []string
}

func (k *secretsKeychain) read() []string {
	k.mu.Lock()
	defer k.mu.Unlock()
	return append([]string(nil), k.reads...)
}

// secretsShell is a window with the owner tab tab-owner of term and the consumer tab tab-keys of keys. tab-owner opens s-plain, a session
// that starts at once, and s-1, a deferred session with the env API_TOKEN of its open.
func secretsShell(t *testing.T) (*tabShell, *ownedHost, *storedHost, *secretsKeychain) {
	t.Helper()
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		if op == "open" {
			session := "s-plain"
			if body["deferred"] == true {
				session = "s-1"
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
		keychain.mu.Lock()
		keychain.reads = append(keychain.reads, call["plugin"]+"."+call["key"])
		keychain.mu.Unlock()
		switch call["key"] {
		case "broken":
			return nil, errors.New("keychain is locked")
		case "token":
			return map[string]any{"found": true, "value": secretsStoredValue}, nil
		}
		return map[string]any{"found": false, "value": ""}, nil
	}
	stored := &storedHost{installed: secretsPlugins, extra: extra,
		projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term"), tab("tab-keys", "keys")))}}
	f := newTabShell(t, stored)
	f.open(t)
	for _, params := range []string{plainOpenParams, `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"env":[{"name":"API_TOKEN","value":"open-value"}],"deferred":true}`} {
		if _, err := runOn(t, f, "core.session.open", "tab-owner", params); err != nil {
			t.Fatalf("core.session.open: %v", err)
		}
	}
	return f, owned, stored, keychain
}

const secretsToken = `{"name":"API_TOKEN","plugin":"keys","key":"token"}`

func TestSessionSecretsRefusesInItsOrderBeforeAnyReadOrRequest(t *testing.T) {
	f, owned, _, keychain := secretsShell(t)
	before := len(owned.sent())
	for _, c := range []struct{ surface, params, refusal string }{
		// The form of secrets, before the session: the session of these requests is not open.
		{"tab-keys", `{"session":"s-missing"}`, "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"},
		{"tab-keys", `{"session":"s-missing","secrets":[]}`, "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"},
		{"tab-keys", `{"session":"s-missing","secrets":{"name":"A"}}`, "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"},
		{"tab-keys", `{"session":"s-missing","secrets":[null]}`, "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"},
		{"tab-keys", `{"session":"s-missing","secrets":[{"name":"","plugin":"keys","key":"token"}]}`, "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"},
		{"tab-keys", `{"session":"s-missing","secrets":[` + secretsToken + `,{"name":"A=B","plugin":"keys","key":"token"}]}`, "core.session.secrets secrets[1] name must be a non-empty text without = or NUL"},
		{"tab-keys", `{"session":"s-missing","secrets":[{"name":"A\u0000B","plugin":"keys","key":"token"}]}`, "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"},
		{"tab-keys", `{"session":"s-missing","secrets":[{"name":"API_TOKEN","plugin":"keys","key":"token","value":"x"}]}`, "core.session.secrets secrets[0] has unknown member value"},
		{"tab-keys", `{"session":"s-missing","secrets":[{"name":"A","plugin":"keys"}]}`, "core.session.secrets secrets[0] plugin and key must be non-empty texts"},
		{"tab-keys", `{"session":"s-missing","secrets":[{"name":"A","plugin":"","key":"token"}]}`, "core.session.secrets secrets[0] plugin and key must be non-empty texts"},
		{"tab-keys", `{"session":"s-missing","secrets":[` + secretsToken + `,{"name":"API_TOKEN","plugin":"keys","key":"empty"}]}`, "core.session.secrets secret API_TOKEN is given twice"},
		// The session, before the settings: the caller of these requests is no consumer.
		{"tab-owner", `{"session":"s-missing","secrets":[` + secretsToken + `]}`, "session s-missing is not open"},
		{"tab-owner", `{"session":"s-plain","secrets":[` + secretsToken + `]}`, "session s-plain is not deferred"},
		// Each setting in its order, before any read.
		{"tab-keys", `{"session":"s-1","secrets":[{"name":"A","plugin":"keys","key":"name"},` + secretsToken + `]}`, "secret keys.name is not a declared secret setting"},
		{"tab-owner", `{"session":"s-1","secrets":[` + secretsToken + `]}`, "secret keys.token is read by keys only"},
		{"tab-keys", `{"session":"s-1","secrets":[` + secretsToken + `,{"name":"B","plugin":"keys","key":"other"}]}`, "secret keys.other is read by term only"},
	} {
		if _, err := runOn(t, f, "core.session.secrets", c.surface, c.params); err == nil || err.Error() != c.refusal {
			t.Fatalf("core.session.secrets %s from %s: error = %v, want %q", c.params, c.surface, err, c.refusal)
		}
	}
	equal(t, len(keychain.read()), 0)
	// After the reads: a setting without a stored value and a keychain failure send nothing.
	for _, c := range []struct{ params, refusal string }{
		{`{"session":"s-1","secrets":[` + secretsToken + `,{"name":"EMPTY","plugin":"keys","key":"empty"}]}`, "secret keys.empty has no stored value for variable EMPTY"},
		{`{"session":"s-1","secrets":[{"name":"BROKEN","plugin":"keys","key":"broken"}]}`, "secret keys.broken: keychain is locked"},
	} {
		if _, err := runOn(t, f, "core.session.secrets", "tab-keys", c.params); err == nil || err.Error() != c.refusal {
			t.Fatalf("core.session.secrets %s: error = %v, want %q", c.params, err, c.refusal)
		}
	}
	equal(t, len(owned.sent()), before)
}

func TestSessionSecretsSendsTheReadValuesInOneEnvMessageUnderTheOwner(t *testing.T) {
	f, owned, stored, keychain := secretsShell(t)
	before := len(owned.sent())
	value, err := runOn(t, f, "core.session.secrets", "tab-keys", `{"session":"s-1","secrets":[`+secretsToken+`]}`)
	if err != nil {
		t.Fatalf("core.session.secrets: %v", err)
	}
	equal(t, value, map[string]any{})
	equal(t, keychain.read(), []string{"keys.token"})
	sent := owned.sent()[before:]
	equal(t, len(sent), 1)
	equal(t, sent[0].surface, "tab-owner")
	equal(t, sent[0].body, map[string]any{"operation": "env", "session": "s-1", "env": []any{map[string]any{"name": "API_TOKEN", "value": secretsStoredValue}}})
	// The owner starts the session as before; a later request is refused as started.
	if _, err := runOn(t, f, "core.session.start", "tab-owner", startParams); err != nil {
		t.Fatalf("core.session.start: %v", err)
	}
	if _, err := runOn(t, f, "core.session.secrets", "tab-keys", `{"session":"s-1","secrets":[`+secretsToken+`]}`); err == nil || err.Error() != "session s-1 has started" {
		t.Fatalf("core.session.secrets after the start: error = %v, want session s-1 has started", err)
	}
	f.settle()
	records, err := json.Marshal(stored.batches)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(records), secretsStoredValue) {
		t.Fatalf("a log record of the window holds the secret value")
	}
	sessions, err := f.shell.Registry().Read("core.sessions")
	if err != nil {
		t.Fatal(err)
	}
	status, err := json.Marshal(sessions)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(status), secretsStoredValue) {
		t.Fatalf("core.sessions holds the secret value")
	}
}
