package adapter

// Checks the record of the calls of the pages that the bound type of the Wails binding service writes (bindings.go).

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"testing"
)

// recordedCalls is a host with a method of each argument count and each kind of reply.
type recordedCalls struct{}

func (recordedCalls) Echo(value json.RawMessage) (json.RawMessage, error) { return value, nil }

func (recordedCalls) Join(first, second json.RawMessage) (string, error) {
	return string(first) + string(second), nil
}

func (recordedCalls) Refuse(value json.RawMessage) error {
	return errors.New("refused " + string(value))
}

func (recordedCalls) Stop() {}

// Each call of a page is one line `call <json>` in the order of the calls, with the page name of the method, the one argument as
// the payload, no payload for a call without an argument and the list for a call with several, the correlation identifiers (an
// empty list for none) and the reply of the host as the result or the error.
// contract: wailsv3.bindings.records-each-call-of-a-page
func TestTheBoundTypeRecordsEachCallOfAPageWithItsReply(t *testing.T) {
	var written bytes.Buffer
	RecordCallsTo(&written)
	t.Cleanup(func() { RecordCallsTo(nil) })
	bindings, err := NewBindings(recordedCalls{})
	if err != nil {
		t.Fatal(err)
	}
	for _, call := range []struct {
		method  string
		args    []json.RawMessage
		cids    []string
		failure string
	}{
		{"Echo", []json.RawMessage{json.RawMessage(`{"a":1}`)}, []string{"cid-1"}, ""},
		{"Stop", nil, nil, ""},
		{"Join", []json.RawMessage{json.RawMessage(`1`), json.RawMessage(`2`)}, nil, ""},
		{"Refuse", []json.RawMessage{json.RawMessage(`3`)}, nil, "refused 3"},
		{"Absent", nil, nil, "unknown host call: Absent"},
	} {
		reply, err := bindings.Call(context.Background(), call.method, call.args, call.cids)
		switch {
		case call.failure == "" && err != nil:
			t.Fatalf("the call %s failed with %v", call.method, err)
		case call.failure != "" && (err == nil || err.Error() != call.failure || reply != nil):
			t.Fatalf("the call %s answered %v, %v; want the error %q", call.method, reply, err, call.failure)
		}
	}
	want := []map[string]any{
		{"name": "echo", "payload": map[string]any{"a": 1.0}, "cids": []any{"cid-1"}, "result": map[string]any{"a": 1.0}},
		{"name": "stop", "payload": nil, "cids": []any{}, "result": nil},
		{"name": "join", "payload": []any{1.0, 2.0}, "cids": []any{}, "result": "12"},
		{"name": "refuse", "payload": 3.0, "cids": []any{}, "error": "refused 3"},
		{"name": "absent", "payload": nil, "cids": []any{}, "error": "unknown host call: Absent"},
	}
	lines := strings.Split(strings.TrimSuffix(written.String(), "\n"), "\n")
	if len(lines) != len(want) {
		t.Fatalf("the record holds %d lines, want %d:\n%s", len(lines), len(want), written.String())
	}
	for i, line := range lines {
		text, ok := strings.CutPrefix(line, "call ")
		if !ok {
			t.Fatalf("line %d %q does not start with `call `", i, line)
		}
		var got map[string]any
		if err := json.Unmarshal([]byte(text), &got); err != nil {
			t.Fatalf("line %d %q is no JSON object: %v", i, line, err)
		}
		if !reflect.DeepEqual(got, want[i]) {
			t.Errorf("line %d is %v, want %v", i, got, want[i])
		}
	}
}

// Without a writer the bound type answers the call and writes no line.
// contract: wailsv3.bindings.records-each-call-of-a-page
func TestTheBoundTypeWritesNoLineWithoutAWriter(t *testing.T) {
	var written bytes.Buffer
	RecordCallsTo(&written)
	RecordCallsTo(nil)
	bindings, err := NewBindings(recordedCalls{})
	if err != nil {
		t.Fatal(err)
	}
	result, err := bindings.Call(context.Background(), "Echo", []json.RawMessage{json.RawMessage(`"kept"`)}, nil)
	if err != nil || string(result.(json.RawMessage)) != `"kept"` {
		t.Fatalf("the call answered %v, %v; want the argument", result, err)
	}
	if written.Len() != 0 {
		t.Fatalf("a call without a writer wrote %q", written.String())
	}
}

// A host whose method has a shape that the entrance cannot call is refused when the bound type is made.
// contract: wailsv3.bindings.records-each-call-of-a-page
func TestTheBoundTypeRefusesAHostMethodThatTheEntranceCannotCall(t *testing.T) {
	_, err := NewBindings(uncallable{})
	if err == nil || !strings.Contains(err.Error(), "host calls: host method Take takes int") {
		t.Fatalf("NewBindings answered %v, want the refusal of the method Take", err)
	}
}

// uncallable is a host whose method takes an argument that a page cannot pass.
type uncallable struct{}

func (uncallable) Take(int) {}
