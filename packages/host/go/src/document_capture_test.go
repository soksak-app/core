package host

import (
	"context"
	"encoding/json"
	"regexp"
	"testing"
)

// contract: documents.capture.still-only
// A capture whose mode is not still is refused before any region is read, so the host starts no native capture for it.
func TestACaptureModeOtherThanStillIsRefusedBeforeTheRegionIsRead(t *testing.T) {
	p := documentAttachSurfaces(t)
	request := DocumentRequest{Surface: "probe-surface", Document: "page"}
	_, err := p.s.captureDocument(0, request, CaptureOptions{Mode: "sequence"})
	if err == nil || err.Error() != "document capture mode sequence is not implemented by the host" {
		t.Fatalf("a sequence capture was not refused by the mode rule: %v", err)
	}
}

// contract: documents.capture.reply
// The reply of native is {path} for a written PNG and {error} for a refusal, and any other reply is an invalid reply.
func TestParseDocumentCaptureReadsThePathOrTheRefusal(t *testing.T) {
	path, err := ParseDocumentCapture(`{"path":"/cfg/logs/captures/region-a-1/still.png"}`)
	if err != nil || path != "/cfg/logs/captures/region-a-1/still.png" {
		t.Fatalf("a path reply gave %q, %v", path, err)
	}
	if _, err := ParseDocumentCapture(`{"error":"document region is not shown"}`); err == nil || err.Error() != "document region is not shown" {
		t.Fatalf("a refusal reply gave %v", err)
	}
	for _, reply := range []string{`{}`, `not json`, `{"path":"","error":null}`} {
		if _, err := ParseDocumentCapture(reply); err == nil {
			t.Fatalf("the invalid reply %s was accepted", reply)
		}
	}
}

// contract: documents.capture.id
// The id of a capture is a 32-character lowercase hexadecimal string, minted by the host for each capture.
func TestEachCaptureGetsA32CharacterLowercaseHexID(t *testing.T) {
	pattern := regexp.MustCompile(`^[0-9a-f]{32}$`)
	first, err := newCaptureID()
	if err != nil {
		t.Fatal(err)
	}
	second, err := newCaptureID()
	if err != nil {
		t.Fatal(err)
	}
	if !pattern.MatchString(first) || !pattern.MatchString(second) || first == second {
		t.Fatalf("the capture ids are %q and %q, want two distinct 32-character lowercase hexadecimal strings", first, second)
	}
}

// callerFrontend is the main window of the probe, with the window id 1, which the authorization of a surface call requires to be
// the main window of the surface.
type callerFrontend struct{ openFrontend }

func (*callerFrontend) ID() uint { return 1 }

// A capture call through the binding entrance replies with the 32-character id at once, and the event of the capture carries that
// id with the refusal of native: the probe attaches the region without placing it on the surface, so the native view is hidden and
// native refuses with the text of docs/spec/native-surfaces.md#region-capture.
// contract: documents.capture.call-replies-id-then-event
func TestDocumentCaptureThroughTheBindingsRepliesAnIDAndSendsTheEvent(t *testing.T) {
	p := documentAttachSurfaces(t)
	surfaces := p.s
	key, request := DocumentKey{Surface: "probe-surface", Name: "page"}, DocumentRequest{Surface: "probe-surface", Document: "page"}
	if err := surfaces.attachCheckedDocument(key, request); err != nil {
		t.Fatalf("the attach of the region: %v", err)
	}
	frontend := &callerFrontend{openFrontend{native: p.window}}
	surfaces.window = frontend
	surfaces.host.windows = map[uint]*Surfaces{frontend.ID(): surfaces}
	surfaces.host.workspace = &Workspace{directory: t.TempDir()}
	bindings, err := NewBindings(surfaces.host, "host.test")
	if err != nil {
		t.Fatal(err)
	}
	ctx := WithFrontend(context.Background(), frontend)
	args := []json.RawMessage{json.RawMessage(`{"surface":"probe-surface","document":"page","options":{"mode":"still"}}`)}
	result, err := bindings.Call(ctx, "DocumentCapture", args, nil)
	if err != nil {
		t.Fatalf("documentCapture through the bindings: %v", err)
	}
	reply, ok := result.(DocumentCaptureReply)
	if !ok || !regexp.MustCompile(`^[0-9a-f]{32}$`).MatchString(reply.ID) {
		t.Fatalf("the reply is %#v, want a DocumentCaptureReply with a 32-character lowercase id", result)
	}
	event := p.wait(t, "the document-capture event of the call", func(e hostEvent) bool {
		data, ok := e.data.(map[string]any)
		return e.name == "document-capture" && ok && data["id"] == reply.ID
	})
	data := event.data.(map[string]any)
	if data["surface"] != "probe-surface" || data["document"] != "page" {
		t.Fatalf("the event names surface %v and document %v, want probe-surface and page", data["surface"], data["document"])
	}
	if data["error"] != "document region is not shown" {
		t.Fatalf("the event carries %v, want the refusal of native for a hidden region", data)
	}
}
