package adapter

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The bound type passes the project-shown call of the page to the method ProjectShown of the host, which decodes its request.
// contract: projects.shown-command-is-registered
func TestTheBoundTypeServesProjectShown(t *testing.T) {
	bindings, err := NewBindings(&host.Host{})
	if err != nil {
		t.Fatal(err)
	}
	_, err = bindings.Call(context.Background(), "ProjectShown", []json.RawMessage{json.RawMessage(`true`)}, nil)
	if err == nil || err.Error() != "argument request must be an object, not a boolean" {
		t.Fatalf("ProjectShown error = %v", err)
	}
}

// The bound type passes the plugins starter call of the page to the method PluginsStarter of the host, which refuses a state that
// is not a string with the argument error of its decoder.
// contract: plugins.starter.rejects-invalid-request
func TestTheBoundTypeRefusesAPluginsStarterStateOfAnotherType(t *testing.T) {
	bindings, err := NewBindings(&host.Host{})
	if err != nil {
		t.Fatal(err)
	}
	_, err = bindings.Call(context.Background(), "PluginsStarter", []json.RawMessage{json.RawMessage(`{"state":3}`)}, nil)
	if err == nil || !strings.Contains(err.Error(), "argument request.state must be a string") {
		t.Fatalf("PluginsStarter error = %v", err)
	}
}

// noValue is a host with a method of each shape that answers no value.
type noValue struct{}

func (noValue) Stop() {}

func (noValue) Absent(value json.RawMessage) (any, error) { return nil, nil }

func (noValue) Persist(value json.RawMessage) error { return nil }

// The Wails transport writes `{}` for a nil result (pkg/application/transport_http.go, HTTPTransport.json) and json.Marshal(result)
// for another one, so the bound type returns a value that encodes as `null` for a method that returns no value or a nil value.
// contract: binding.reply.absent-value-is-null
func TestACallOfTheBoundTypeWithoutAValueRepliesNull(t *testing.T) {
	bindings, err := NewBindings(noValue{})
	if err != nil {
		t.Fatal(err)
	}
	for _, call := range []struct {
		method string
		args   []json.RawMessage
	}{
		{"Absent", []json.RawMessage{json.RawMessage(`1`)}},
		{"Stop", nil},
		{"Persist", []json.RawMessage{json.RawMessage(`"x"`)}},
	} {
		result, err := bindings.Call(context.Background(), call.method, call.args, nil)
		if err != nil {
			t.Fatal(err)
		}
		if result == nil {
			t.Fatalf("%s returned a nil result, which the transport writes as {}", call.method)
		}
		reply, err := json.Marshal(result)
		if err != nil || string(reply) != "null" {
			t.Fatalf("%s replies %s, %v, want null", call.method, reply, err)
		}
	}
}
