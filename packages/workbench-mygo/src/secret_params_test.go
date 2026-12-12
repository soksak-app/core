package workbench

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"
)

// A secret parameter (docs/spec/exposure.md#command-parameters) reaches its command with its value, and the watcher of the run
// receives the member with the secret mark in its place. The command is the declared core.settings.secret.set, whose value is secret.
func TestTheWatcherOfARunReceivesTheSecretMarkNotTheValue(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	registry := NewRegistry(declared)
	var received string
	registry.Command("core.settings.secret.set", func(params json.RawMessage) (any, error) {
		received = string(params)
		return nil, nil
	})
	var observed []string
	registry.Watch(func(name string, params json.RawMessage) func(value any, err error) {
		observed = append(observed, name+" "+string(params))
		return func(any, error) {}
	})
	if _, err := registry.Run("core.settings.secret.set", json.RawMessage(`{"plugin":"probe","key":"token","value":"SECRET-VALUE"}`)); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(received, "SECRET-VALUE") {
		t.Fatalf("the command received %s, want the value of the secret parameter", received)
	}
	want := []string{`core.settings.secret.set {"key":"token","plugin":"probe","value":"<secret>"}`}
	if !slices.Equal(observed, want) {
		t.Fatalf("the watcher observed %q, want %q", observed, want)
	}
}

// A host call that carries a secret value (docs/spec/logging.md) writes the value as the secret mark in the transcript.
func TestTheTranscriptWritesASecretValueAsTheSecretMark(t *testing.T) {
	var lines []string
	var sent []func()
	transcript := NewTranscript(func(line string, done func()) {
		lines = append(lines, line)
		sent = append(sent, done)
	})
	transcript.Set(true)
	transcript.Record("secretSet", map[string]string{"plugin": "probe", "key": "token", "value": "SECRET-VALUE"}, nil, nil)
	transcript.Record("secretGet", map[string]string{"plugin": "probe", "key": "token"}, map[string]any{"found": true, "value": "SECRET-VALUE"}, nil)
	sent[0]()
	sent[1]()
	want := []string{
		`host secretSet {"key":"token","plugin":"probe","value":"<secret>"} -> null`,
		`host secretGet {"key":"token","plugin":"probe"} -> {"found":true,"value":"<secret>"}`,
	}
	if !slices.Equal(lines, want) {
		t.Fatalf("the transcript sent %q, want %q", lines, want)
	}
}

// The key of an account of a custom provider is a secret value: accountKeySet carries it and accountKeyGet answers it
// (docs/spec/native-surfaces.md#account-runs).
func TestTheTranscriptWritesTheAccountKeyAsTheSecretMark(t *testing.T) {
	var lines []string
	var sent []func()
	transcript := NewTranscript(func(line string, done func()) {
		lines = append(lines, line)
		sent = append(sent, done)
	})
	transcript.Set(true)
	transcript.Record("accountKeySet", map[string]string{"plugin": "agents", "id": "mesh", "value": "fake-key-0000"}, nil, nil)
	transcript.Record("accountKeyGet", map[string]string{"plugin": "agents", "id": "mesh"}, map[string]any{"found": true, "value": "fake-key-0000"}, nil)
	sent[0]()
	sent[1]()
	want := []string{
		`host accountKeySet {"id":"mesh","plugin":"agents","value":"<secret>"} -> null`,
		`host accountKeyGet {"id":"mesh","plugin":"agents"} -> {"found":true,"value":"<secret>"}`,
	}
	if !slices.Equal(lines, want) {
		t.Fatalf("the transcript sent %q, want %q", lines, want)
	}
}

// The env member of the open body of an owned session is a secret value, so a sidecar request line writes it as the secret mark
// (docs/spec/persistent-services.md#owned-session-messages).
func TestTheTranscriptWritesTheEnvOfAnOwnedSessionOpenAsTheSecretMark(t *testing.T) {
	var lines []string
	var sent []func()
	transcript := NewTranscript(func(line string, done func()) {
		lines = append(lines, line)
		sent = append(sent, done)
	})
	transcript.Set(true)
	body := map[string]any{"operation": "open", "env": []any{map[string]any{"name": "TOKEN", "value": "SECRET-VALUE"}}}
	transcript.Record("sidecarSend", map[string]any{"sidecar": "@scope/x", "surface": "tab-owner", "body": body, "cids": []string{"c1"}, "answer": true}, map[string]any{"session": "s-1"}, nil)
	sent[0]()
	want := []string{`host sidecarSend {"answer":true,"body":{"env":"<secret>","operation":"open"},"cids":["c1"],"sidecar":"@scope/x","surface":"tab-owner"} -> {"session":"s-1"}`}
	if !slices.Equal(lines, want) {
		t.Fatalf("the transcript sent %q, want %q", lines, want)
	}
}
