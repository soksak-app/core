package workbench

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"
)

// A secret parameter (docs/spec/exposure.md#command-parameters) reaches its command with its value, and the watcher of the run
// receives the members with the secret mark in its place.
func TestTheWatcherOfARunReceivesTheSecretMarkNotTheValue(t *testing.T) {
	declared := &Declarations{Commands: map[string]bool{"probe.store": true}, params: map[string]json.RawMessage{
		"probe.store": json.RawMessage(`{"type":"object","properties":{"token":{"type":"string","secret":true},"label":{"type":"string"}},"required":["token"]}`),
	}}
	registry := NewRegistry(declared)
	var received string
	registry.Command("probe.store", func(params json.RawMessage) (any, error) {
		received = string(params)
		return nil, nil
	})
	var observed []string
	registry.Watch(func(name string, params json.RawMessage) func(value any, err error) {
		observed = append(observed, name+" "+string(params))
		return func(any, error) {}
	})
	if _, err := registry.Run("probe.store", json.RawMessage(`{"token":"SECRET-VALUE","label":"visible"}`)); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(received, "SECRET-VALUE") {
		t.Fatalf("the command received %s, want the value of the secret parameter", received)
	}
	want := []string{`probe.store {"label":"visible","token":"<secret>"}`}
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
