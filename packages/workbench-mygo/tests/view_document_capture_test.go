package workbench_test

import (
	"context"
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A still capture of a document region is sent to the host with its document and options. The view receives the id that the host
// minted at once as the reply, and the result arrives later as the document-capture event (docs/spec/native-surfaces.md#region-capture).
func TestViewCallCapturesARegionAndRepliesWithTheHostID(t *testing.T) {
	const id = "0123456789abcdef0123456789abcdef"
	stored := &surfaceHost{}
	stored.calls = map[string]workbench.HostCall{"documentCapture": func(_ context.Context, argument json.RawMessage) (any, error) {
		stored.hostNameMu.Lock()
		defer stored.hostNameMu.Unlock()
		stored.hostName = append(stored.hostName, "documentCapture "+string(argument))
		return map[string]any{"id": id}, nil
	}}
	f := surfaceShellOn(t, installedDocument, stored)
	surface := anySurface(t, stored)
	reply := viewCall(t, f, stored, surface, "document.capture", map[string]any{"name": "page", "options": map[string]any{"mode": "still"}})
	result, ok := reply["result"].(map[string]any)
	if reply["error"] != nil || !ok || result["id"] != id {
		t.Fatalf("the reply is %v", reply)
	}
	want := fmt.Sprintf(`documentCapture {"document":"page","options":{"mode":"still"},"surface":%q}`, surface)
	if !slices.Contains(stored.hostName, want) {
		t.Fatalf("the host calls are %v", stored.hostName)
	}
}

// The document-capture event reaches the view that subscribed to it, so the view learns the file of its capture.
func TestTheDocumentCaptureEventReachesTheViewThatSubscribed(t *testing.T) {
	stored := &surfaceHost{}
	f := surfaceShellOn(t, installedDocument, stored)
	surface := anySurface(t, stored)
	viewCall(t, f, stored, surface, "runtime.native.on", map[string]any{"name": "document-capture"})
	f.shell.Event("document-capture", []any{map[string]any{"surface": surface, "document": "page",
		"id": "0123456789abcdef0123456789abcdef", "path": "/config/logs/captures/page.png"}})
	f.settle()
	delivered := slices.ContainsFunc(stored.hostName, func(line string) bool {
		return strings.HasPrefix(line, "viewEvent ") && strings.Contains(line, `"event":"document-capture"`)
	})
	if !delivered {
		t.Fatalf("the host calls are %v", stored.hostName)
	}
}
