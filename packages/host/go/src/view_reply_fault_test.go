//go:build diagnostics

package host

import (
	"encoding/json"
	"os"
	"os/exec"
	"reflect"
	"strings"
	"testing"
)

// contract: view.call.reply
// The post of a reply that the document refuses fails the reply with its text and leaves the call open, so the end of the process settles
// it. The refusal is the fault point of the post to a view document (faultViewPost), which fails the post as the native post fails when
// the document refuses the message.
func TestViewReplyPostRefusalLeavesCallOpenForProcessEnd(t *testing.T) {
	p := echoViewProbe(t)
	p.ready(t)
	const id = uint64(995)
	if err := p.message(`{"message":{"sok":1,"id":995,"command":"probe.run","params":null}}`); err != nil {
		t.Fatalf("view call: %v", err)
	}
	t.Setenv(faultViewPost, "post")
	var replied error
	p.main(func() {
		replied = p.s.replyView(ViewReplyRequest{Page: "page-1", Surface: "probe-surface", Generation: viewGeneration(p.s, "probe-surface"), ID: id, Result: json.RawMessage(`null`)})
	})
	if replied == nil || replied.Error() != "probe-surface: the view document refused the message" {
		t.Fatalf("refused view reply error: %v", replied)
	}
	if calls := p.openCalls(); !reflect.DeepEqual(calls, []openViewCall{{plugin: "probe", command: "probe.run", id: id}}) {
		t.Fatalf("open calls after refused post: %+v, want the unanswered view call", calls)
	}
}

// contract: view.call.reply
func TestViewReplyPostRefusalReturnsErrorWithoutPostedRecord(t *testing.T) {
	isolateTraceRecords(t)
	p := echoViewProbe(t)
	p.s.name = "main"
	p.ready(t)
	t.Setenv(faultViewPost, "post")
	const id = uint64(993)
	var replied error
	p.main(func() {
		replied = p.s.replyView(ViewReplyRequest{Page: "page-1", Surface: "probe-surface", Generation: viewGeneration(p.s, "probe-surface"), ID: id, Result: json.RawMessage(`null`)})
	})
	if replied == nil || replied.Error() != "probe-surface: the view document refused the message" {
		t.Fatalf("refused post error: %v", replied)
	}
	if hasViewReplyDispatch(t, id, nil) {
		t.Fatalf("refused native post emitted a dispatch record")
	}
}

// contract: log.view-clock-answers-without-policy-or-event-write, view.log.uses-direct-writer, log.view-request-accepts-only-declared-clock-and-batch-fields, view.log.same-id-replies, log.view-batch.binds-ready-page-and-native-surface, log.view-batch.rejects-foreign-source-without-partial-write, log.view-batch-requires-page-start-to-match-ready-origin, log.view-batch-requires-a-nonempty-page-start-url, log.view-batch-refuses-a-caller-supplied-surface, log.view-batch-rejects-a-foreign-plugin-prefix
func TestViewRuntimeLogClockRepliesWithoutWorkbenchRelay(t *testing.T) {
	if config := os.Getenv(viewLogDeliveryChild); config != "" {
		log := startViewRecordWriter(t, config)
		s := readyViewLogSurfaces(t, log)
		var events []hostEvent
		s.events = func(name string, data any) { events = append(events, hostEvent{name, data}) }
		if err := log.Flush(); err != nil {
			t.Fatalf("flush before runtime.log clock: %v", err)
		}
		clockRecordCount := len(viewRecordEvents(t, config))
		// The reply post is refused by the fault point, so the call reaches the end of its path without the native post.
		t.Setenv(faultViewPost, "post")
		message := `{"message":{"sok":1,"id":7,"command":"runtime.log","params":{"action":"clock"}}}`
		if err := s.ViewMessage("probe-surface", message); err == nil || !strings.Contains(err.Error(), "post runtime.log reply") {
			t.Fatalf("runtime.log clock with a refused post: %v, want the post failure", err)
		}
		if len(events) != 0 {
			t.Fatalf("runtime.log clock reached the workbench: %+v, want no relayed event", events)
		}
		reply := viewLogReplyForTest(t, s, 7, map[string]any{"action": "clock"})
		result, ok := reply["result"].(map[string]any)
		if !ok || reply["id"] != float64(7) || result["ts_us"] == nil || result["mono_ns"] == nil {
			t.Fatalf("runtime.log clock reply: %v, want id 7 and host clocks", reply)
		}
		if err := log.Flush(); err != nil {
			t.Fatalf("flush after runtime.log clock: %v", err)
		}
		clockRecords := viewRecordEvents(t, config)
		if len(clockRecords) != clockRecordCount {
			t.Fatalf("runtime.log clock changed event record count: before %d, after %d, records %v", clockRecordCount, len(clockRecords), clockRecords)
		}

		batch := map[string]any{"action": "batch", "events": []any{
			map[string]any{"ts_us": 1234567, "mono_ns": 1234567890, "page": "doc-1", "level": "info", "event": "page.start",
				"fields": map[string]any{"time_origin": 1234.5, "url": "soksak://probe/ui/page.html"}},
			map[string]any{"ts_us": 1234568, "mono_ns": 1234568890, "page": "doc-1", "level": "info", "event": "page.log.clock",
				"fields": map[string]any{"trip_us": 1000, "resolution_us": 1}},
			map[string]any{"ts_us": 1234569, "mono_ns": 1234569890, "page": "doc-1", "level": "info", "event": "plugin.probe.measurement",
				"fields": map[string]any{"sample": "accepted"}},
		}}
		if got := viewLogReplyForTest(t, s, 8, batch); got["id"] != float64(8) || got["result"] != nil {
			t.Fatalf("runtime.log batch reply: %v, want id 8 and null result", got)
		}
		if err := log.Flush(); err != nil {
			t.Fatal(err)
		}
		stored := viewRecordEvents(t, config)
		if len(stored) == 0 {
			t.Fatal("the valid direct batch wrote no events")
		}
		seenStart, seenClock, seenPlugin := false, false, false
		for _, event := range stored {
			switch event["event"] {
			case "page.start":
				fields := event["fields"].(map[string]any)
				seenStart = event["page"] == "doc-1" && fields["time_origin"] == 1234.5
			case "page.log.clock":
				seenClock = event["page"] == "doc-1"
			case "plugin.probe.measurement":
				fields := event["fields"].(map[string]any)
				seenPlugin = event["page"] == "doc-1" && fields["surface"] == "probe-surface" && event["undeclared"] == true
			}
		}
		if !seenStart || !seenClock || !seenPlugin {
			t.Fatalf("stored direct view events: start %t clock %t plugin %t, records %v", seenStart, seenClock, seenPlugin, stored)
		}
		beforeRecords := len(stored)

		invalid := map[string]any{"action": "batch", "events": []any{
			map[string]any{"ts_us": 1234570, "mono_ns": 1234570890, "page": "doc-1", "level": "info", "event": "plugin.probe.atomic",
				"fields": map[string]any{"sample": "must-not-write"}},
			map[string]any{"ts_us": 1234571, "mono_ns": 1234571890, "page": "doc-1", "level": "info", "event": "plugin.other.foreign",
				"fields": map[string]any{"sample": "foreign"}},
		}}
		failure := viewLogReplyForTest(t, s, 9, invalid)
		if failure["id"] != float64(9) || failure["error"].(map[string]any)["code"] != float64(viewLogFailureCode) {
			t.Fatalf("foreign batch reply: %v, want id 9 with error code %d", failure, viewLogFailureCode)
		}
		if !strings.Contains(failure["error"].(map[string]any)["message"].(string), `event "plugin.other.foreign"`) {
			t.Fatalf("foreign batch error: %v, want the offending event name", failure)
		}
		if err := log.Flush(); err != nil {
			t.Fatal(err)
		}
		afterRecords := viewRecordEvents(t, config)
		if len(afterRecords) != beforeRecords {
			t.Fatalf("records after a rejected batch: %d, before %d; batch wrote before validating every owner", len(afterRecords), beforeRecords)
		}
		for _, event := range afterRecords {
			if event["event"] == "plugin.probe.atomic" || event["event"] == "plugin.other.foreign" || event["event"] == "host.view.call" {
				t.Fatalf("direct view log wrote a rejected or relayed event: %v", event)
			}
		}
		invalidRequests := []map[string]any{
			{"action": "clock", "unexpected": true},
			{"action": "batch", "events": []any{}, "unexpected": true},
			{"action": "batch", "events": []any{
				map[string]any{"ts_us": 1234583, "mono_ns": 1234583890, "page": "doc-1", "level": "info", "event": "page.start", "fields": map[string]any{"time_origin": 1234.5, "url": ""}},
			}},
			{"action": "batch", "events": []any{
				map[string]any{"ts_us": 1234580, "mono_ns": 1234580890, "page": "9999", "level": "info", "event": "plugin.probe.wrong-page", "fields": map[string]any{}},
			}},
			{"action": "batch", "events": []any{
				map[string]any{"ts_us": 1234581, "mono_ns": 1234581890, "page": "doc-1", "level": "info", "event": "plugin.probe.supplied-surface", "fields": map[string]any{"surface": "probe-surface"}},
			}},
			{"action": "batch", "events": []any{
				map[string]any{"ts_us": 1234582, "mono_ns": 1234582890, "page": "doc-1", "level": "info", "event": "page.start", "fields": map[string]any{"time_origin": 1234.6, "url": "soksak://probe/ui/page.html"}},
			}},
			{"action": "policy-read"},
			{"action": "policy", "classes": map[string]any{"lifecycle": "off"}},
			{"level": "info", "event": "input.key", "fields": map[string]any{"key": "legacy"}},
		}
		for index, request := range invalidRequests {
			id := uint64(10 + index)
			failure := viewLogReplyForTest(t, s, id, request)
			if failure["id"] != float64(id) || failure["error"].(map[string]any)["code"] != float64(viewLogFailureCode) {
				t.Fatalf("invalid runtime.log request %d reply: %v, want same id and error code %d", index, failure, viewLogFailureCode)
			}
			if err := log.Flush(); err != nil {
				t.Fatal(err)
			}
			if got := len(viewRecordEvents(t, config)); got != beforeRecords {
				t.Fatalf("records after invalid runtime.log request %d: %d, before %d", index, got, beforeRecords)
			}
		}
		return
	}
	config := t.TempDir()
	command := exec.Command(os.Args[0], "-test.run", "^TestViewRuntimeLogClockRepliesWithoutWorkbenchRelay$", "-test.count=1")
	command.Env = append(os.Environ(), viewLogDeliveryChild+"="+config)
	if output, err := command.CombinedOutput(); err != nil {
		t.Fatalf("child runtime.log clock: %v: %s", err, output)
	}
	for _, event := range viewRecordEvents(t, config) {
		if event["event"] == "host.view.call" {
			t.Fatalf("clock event records include a workbench view call: %v", event)
		}
	}
}

// contract: view.log.reply-post-failure-is-reported
func TestViewRuntimeLogNativeReplyPostFailureIsReported(t *testing.T) {
	if config := os.Getenv(viewLogDeliveryChild); config != "" {
		log := startViewRecordWriter(t, config)
		s := readyViewLogSurfaces(t, log)
		// The fault point refuses the post that the native layer would take.
		t.Setenv(faultViewPost, "post")
		handle, err := s.documents.Get(DocumentKey{Surface: "probe-surface", Name: viewRegionName})
		if err != nil {
			t.Fatal(err)
		}
		s.viewReceived("probe-surface", handle, "probe", probeGeneration(s),
			`{"message":{"sok":1,"id":18,"command":"runtime.log","params":{"action":"clock"}}}`)
		if err := log.Flush(); err != nil {
			t.Fatal(err)
		}
		for _, event := range viewRecordEvents(t, config) {
			if event["event"] == "host.record.error" {
				fields := event["fields"].(map[string]any)
				if fields["where"] == "view channel" && strings.Contains(fields["text"].(string), "post runtime.log reply") {
					return
				}
			}
		}
		t.Fatal("a failed native runtime.log reply post was not reported on the view error path")
	}
	config := t.TempDir()
	command := exec.Command(os.Args[0], "-test.run", "^TestViewRuntimeLogNativeReplyPostFailureIsReported$", "-test.count=1")
	command.Env = append(os.Environ(), viewLogDeliveryChild+"="+config)
	if output, err := command.CombinedOutput(); err != nil {
		t.Fatalf("child native post failure: %v: %s", err, output)
	}
}
