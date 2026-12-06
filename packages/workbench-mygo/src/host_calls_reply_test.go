package workbench

import (
	"context"
	"encoding/json"
	"testing"
)

// The rows of the host-call table whose handler returns no value are built by run, send, actOf or doneOf, and each answers the
// workbench with no value, which encodes as the JSON value null.
// contract: binding.reply.absent-value-is-null
func TestHostCallsWithoutAValueAnswerNull(t *testing.T) {
	for name, call := range map[string]HostCall{
		"run":    run(func() {}),
		"send":   send(func(json.RawMessage) error { return nil }),
		"actOf":  actOf(func(context.Context) error { return nil }),
		"doneOf": doneOf(func(context.Context, json.RawMessage) error { return nil }),
	} {
		result, err := call(context.Background(), json.RawMessage(`{}`))
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		reply, err := json.Marshal(result)
		if err != nil || string(reply) != "null" {
			t.Fatalf("%s answers %s, %v, want null", name, reply, err)
		}
	}
}
