package host

import (
	"encoding/json"
	"testing"
)

// contract: view.call.peer-lost
// A view process that ends with a call open ends that call with the reason process-ended, and the host writes
// host.call.peer-lost {plugin, command, reason} for it (docs/spec/native-surfaces.md#view-surfaces).
func TestViewProcessEndWritesPeerLostForEachOpenViewCall(t *testing.T) {
	isolateTraceRecords(t)
	s, views, _ := newLifecycleSurfaces(t)
	s.views = map[string]*nativeWebview{"probe-surface": {}}
	events := recordWindowEvents(s)
	if err := s.viewMessage("probe-surface", `{"message":{"sok":1,"id":7,"command":"probe.run","params":{"a":1}}}`); err != nil {
		t.Fatalf("view call: %v", err)
	}
	if len(*events) != 1 || (*events)[0].name != "view-call" {
		t.Fatalf("events after the view call: %+v, want one view-call event", *events)
	}
	endView(t, s, views, viewTestEpoch)
	got := bufferedTraces(t, "host.call.peer-lost")
	want := map[string]any{"plugin": "probe", "command": "probe.run", "reason": "process-ended"}
	if len(got) != 1 || got[0]["plugin"] != want["plugin"] || got[0]["command"] != want["command"] || got[0]["reason"] != want["reason"] {
		t.Fatalf("host.call.peer-lost records: %v, want one %v", got, want)
	}
}

// contract: view.call.peer-lost
// A reply that the main page sends for a view call ends the call, so a later process end writes no peer-lost for it.
func TestViewCallAnsweredBeforeTheProcessEndWritesNoPeerLost(t *testing.T) {
	isolateTraceRecords(t)
	s, views, _ := newLifecycleSurfaces(t)
	s.views = map[string]*nativeWebview{"probe-surface": {}}
	recordWindowEvents(s)
	generation := probeGeneration(s)
	s.documents.setReadyDocument("probe-surface", generation, "doc-1", 1234.5)
	if err := s.viewMessage("probe-surface", `{"message":{"sok":1,"id":8,"command":"probe.run","params":{}}}`); err != nil {
		t.Fatalf("view call: %v", err)
	}
	// The reply of the main page ends the open call after the host posted it to the view document (replyView).
	s.documents.answerViewCall("probe-surface", generation, 8)
	endView(t, s, views, viewTestEpoch)
	if got := bufferedTraces(t, "host.call.peer-lost"); len(got) != 0 {
		t.Fatalf("host.call.peer-lost after the reply: %v, want none", got)
	}
}

// contract: view.call.reply
func TestSuccessfulViewDeliveryKeepsTheViewAlive(t *testing.T) {
	for _, kind := range []string{"reply", "event", "request"} {
		t.Run(kind, func(t *testing.T) {
			p := echoViewProbe(t)
			p.ready(t)
			lifecycle := p.s.viewRecords()
			lifecycle.track("probe-surface", nil, "probe", "ui/page.html", true)
			generation := viewGeneration(p.s, "probe-surface")
			var err error
			p.main(func() {
				switch kind {
				case "reply":
					err = p.s.replyView(ViewReplyRequest{Page: "page-1", Surface: "probe-surface", Generation: generation, ID: 7, Result: []byte(`null`)})
				case "event":
					_, err = p.s.pushViewEvent(ViewEventRequest{Surface: "probe-surface", Generation: generation, Event: "probe.changed", Data: []byte(`null`)})
				case "request":
					_, err = p.s.pushViewRequest(ViewRequestRequest{Surface: "probe-surface", Generation: generation, ID: 7, Command: "probe.read", Caller: json.RawMessage(`{"kind":"core"}`)})
				}
			})
			if err != nil {
				t.Fatal(err)
			}
			if !lifecycle.live["probe-surface"] {
				t.Fatal("successful message delivery ended the live view")
			}
		})
	}
}

// contract: view.call.peer-lost
// A reload ends the view without a failure (core.tab.reload, core.service.reload, the project switch of a service), so a call that the
// view had open ends with the reason view-reloaded, and its host.call.peer-lost is an info record: the host ended the view on purpose,
// and the new view makes its calls again (docs/spec/native-surfaces.md#view-surfaces).
func TestViewReloadWritesPeerLostAtInfoWithTheReasonViewReloaded(t *testing.T) {
	// A registration of a native call and a status watch are both calls that stay open until the view ends; a service reloaded at
	// the open of a project holds watches of statuses.
	for _, call := range []struct{ command, params string }{
		{"runtime.native.call", `{"name":"registered"}`},
		{"runtime.status.watch", `{"name":"core.grid"}`},
	} {
		t.Run(call.command, func(t *testing.T) {
			isolateTraceRecords(t)
			s, views, _ := newLifecycleSurfaces(t)
			s.views = map[string]*nativeWebview{"probe-surface": {}}
			recordWindowEvents(s)
			if err := s.viewMessage("probe-surface", `{"message":{"sok":1,"id":9,"command":"`+call.command+`","params":`+call.params+`}}`); err != nil {
				t.Fatalf("view call: %v", err)
			}
			if _, err := s.reloadView("probe-surface", viewTestEpoch, closersOf(views)); err != nil {
				t.Fatalf("reload: %v", err)
			}
			records.Lock()
			var levels []Level
			for _, record := range records.buffer {
				if record.event == "host.call.peer-lost" {
					levels = append(levels, record.level)
				}
			}
			got := tracesOf(t, "host.call.peer-lost")
			records.Unlock()
			if len(got) != 1 || got[0]["command"] != call.command || got[0]["reason"] != "view-reloaded" || levels[0] != LevelInfo {
				t.Fatalf("host.call.peer-lost records %v at levels %v, want one with the reason view-reloaded at info", got, levels)
			}
		})
	}
}
