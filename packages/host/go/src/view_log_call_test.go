// The call `Log` of an additional document of a window (docs/spec/logging.md#policy): a surface or a modal document takes the log
// policy from the host through the native bridge, as the main page takes it through its binding.
package host

import (
	"encoding/json"
	"reflect"
	"testing"
)

// contract: log.policy.read-answers-the-policy-in-force
func TestADocumentOfTheNativeBridgeReadsThePolicyThroughTheCallLog(t *testing.T) {
	log := startNativeTestLog(t)
	s := &Surfaces{host: &Host{events: log}}
	reply, err := runNative(s, 7, nativeCall{Method: "Log", Args: []json.RawMessage{json.RawMessage(`{"action":"policy-read"}`)}})
	if err != nil {
		t.Fatalf("the call Log of a document failed: %v", err)
	}
	classes, ok := reply.(map[string]any)["classes"]
	if !ok {
		t.Fatalf("the reply %v has no classes", reply)
	}
	want, err := LogCommand(log, map[string]any{"action": "policy-read"})
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(classes, want.Classes) {
		t.Fatalf("the document reads the classes %v, want %v", classes, want.Classes)
	}
	clock, err := runNative(s, 7, nativeCall{Method: "Log", Args: []json.RawMessage{json.RawMessage(`{"action":"clock"}`)}})
	if err != nil || clock == nil {
		t.Fatalf("the call Log with the action clock answered %v, %v; want the clocks of the host", clock, err)
	}
}
