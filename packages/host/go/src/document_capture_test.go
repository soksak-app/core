package host

import (
	"context"
	"encoding/json"
	"regexp"
	"strings"
	"testing"
)

// contract: documents.capture.mode-refusal
// A capture whose mode is neither still, sequence nor scroll is refused before any region is read, so the host starts no native capture.
func TestAnUnknownCaptureModeIsRefusedBeforeTheRegionIsRead(t *testing.T) {
	p := documentAttachSurfaces(t)
	request := DocumentRequest{Surface: "probe-surface", Document: "page"}
	_, err := p.s.captureDocument(0, request, CaptureOptions{Mode: "video"})
	if err == nil || err.Error() != "document capture mode video is not implemented by the host" {
		t.Fatalf("a video capture was not refused by the mode rule: %v", err)
	}
}

// contract: documents.capture.sequence-native
// A valid sequence capture is handed to the native capture module with its options, so the host refuses no sequence.
func TestAValidSequenceCaptureIsHandedToTheNativeModule(t *testing.T) {
	p := documentAttachSurfaces(t)
	request := DocumentRequest{Surface: "probe-surface", Document: "page"}
	_, err := p.s.captureDocument(0, request, CaptureOptions{Mode: "sequence", Every: 100, Count: 2})
	if err != nil && strings.Contains(err.Error(), "not implemented by the host") {
		t.Fatalf("a valid sequence capture is refused by the host: %v", err)
	}
}

// contract: documents.capture.options-validate
// The options of a sequence capture need an interval above zero and a bound, count or for, above zero; the other modes need no fields.
func TestTheOptionsOfEachCaptureModeAreValidatedBeforeNativeStarts(t *testing.T) {
	cases := []struct {
		name    string
		options CaptureOptions
		want    string
	}{
		{"still needs no field", CaptureOptions{Mode: "still"}, ""},
		{"scroll needs no field", CaptureOptions{Mode: "scroll"}, ""},
		{"sequence with count", CaptureOptions{Mode: "sequence", Every: 100, Count: 2}, ""},
		{"sequence with for", CaptureOptions{Mode: "sequence", Every: 100, For: 500}, ""},
		{"sequence without a bound", CaptureOptions{Mode: "sequence", Every: 100}, "sequence capture needs count or for above zero"},
		{"sequence with a negative count", CaptureOptions{Mode: "sequence", Every: 100, Count: -1}, "sequence capture needs count or for above zero"},
		{"sequence without an interval", CaptureOptions{Mode: "sequence", Count: 2}, "sequence capture needs every above zero"},
		{"unknown mode", CaptureOptions{Mode: "video"}, "document capture mode video is not implemented by the host"},
	}
	for _, c := range cases {
		err := validateCaptureOptions(c.options)
		got := ""
		if err != nil {
			got = err.Error()
		}
		if got != c.want {
			t.Errorf("%s: validation answered %q, want %q", c.name, got, c.want)
		}
	}
}

// contract: documents.capture.frames-reply
// The reply of native for a sequence is {frames, count}, and a path or a refusal is read as before.
func TestParseDocumentCaptureResultReadsTheFramesOfASequence(t *testing.T) {
	result, err := ParseDocumentCaptureResult(`{"frames":["/c/1.png","/c/2.png"],"count":2}`)
	if err != nil || len(result.Frames) != 2 || result.Frames[1] != "/c/2.png" || result.Count != 2 || result.Path != "" {
		t.Fatalf("a frames reply gave %+v, %v", result, err)
	}
	result, err = ParseDocumentCaptureResult(`{"path":"/c/still.png"}`)
	if err != nil || result.Path != "/c/still.png" {
		t.Fatalf("a path reply gave %+v, %v", result, err)
	}
	if _, err := ParseDocumentCaptureResult(`{"error":"document region is not shown"}`); err == nil || err.Error() != "document region is not shown" {
		t.Fatalf("a refusal reply gave %v", err)
	}
	if _, err := ParseDocumentCaptureResult(`{"count":2}`); err == nil {
		t.Fatal("a reply with a count and no frames was accepted")
	}
}

// contract: documents.capture.reply
// The reply of native is {path} for a written PNG and {error} for a refusal, and any other reply is an invalid reply.
func TestParseDocumentCaptureReadsThePathOrTheRefusal(t *testing.T) {
	result, err := ParseDocumentCaptureResult(`{"path":"/cfg/logs/captures/region-a-1/still.png"}`)
	if err != nil || result.Path != "/cfg/logs/captures/region-a-1/still.png" {
		t.Fatalf("a path reply gave %+v, %v", result, err)
	}
	if _, err := ParseDocumentCaptureResult(`{"error":"document region is not shown"}`); err == nil || err.Error() != "document region is not shown" {
		t.Fatalf("a refusal reply gave %v", err)
	}
	for _, reply := range []string{`{}`, `not json`, `{"path":"","error":null}`} {
		if _, err := ParseDocumentCaptureResult(reply); err == nil {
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

// A capture request without a mode is refused with the text that the Rust host gives it, before the region is read.
// contract: documents.capture.options-required
func TestACaptureWithoutAModeIsRefusedWithTheRequirement(t *testing.T) {
	err := validateCaptureOptions(CaptureOptions{})
	if err == nil || err.Error() != "document capture needs options with a mode" {
		t.Fatalf("a capture without a mode answered %v; want the refusal document capture needs options with a mode", err)
	}
}
