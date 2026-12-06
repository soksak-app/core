// The record of the endpoint methods (docs/spec/logging.md#entrances): every request of a client is the event
// `host.endpoint.call` with the performance trace off.
package host_test

import (
	"fmt"
	"strings"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// endpointCalls flushes the writer and returns the events `host.endpoint.call` that it stored, in order.
func endpointCalls(t *testing.T, log *host.EventLog) []map[string]any {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var calls []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "host.endpoint.call" {
			calls = append(calls, event)
		}
	}
	return calls
}

// contract: endpoint.record.call-is-an-event
func TestAnEndpointRequestIsAnEventWhileTheTraceIsOff(t *testing.T) {
	log := support.UseEventLog(t)
	if host.PerformanceEnabled() {
		t.Fatal("the performance trace is on")
	}
	_, address, _, _ := servePage(t,
		pageExchange("status.get", `{"name":"core.layout"}`, `null`),
		pageExchange("status.watch", `{"name":"core.layout"}`, `null`),
		// The close of the connection at the end of the test ends its watch, so the endpoint sends this unwatch to the page.
		pageExchange("status.unwatch", `{"name":"core.layout"}`, `null`))
	conn := dial(t, address)
	call(t, conn, 1, "windows.list", nil)
	call(t, conn, 2, "status.get", map[string]any{"window": "main", "name": "core.layout"})
	call(t, conn, 3, "status.watch", map[string]any{"window": "main", "name": "core.layout"})
	calls := endpointCalls(t, log)
	if len(calls) != 3 {
		t.Fatalf("%d events host.endpoint.call, want 3: %v", len(calls), calls)
	}
	want := []struct{ name, args string }{
		{"windows.list", "null"},
		{"status.get", `{"name":"core.layout","window":"main"}`},
		{"status.watch", `{"name":"core.layout","window":"main"}`},
	}
	for i, c := range calls {
		fields := c["fields"].(map[string]any)
		if c["layer"] != "host" || c["level"] != "debug" || fields["name"] != want[i].name || fields["ok"] != true ||
			fields["truncated"] != false || fields["micros"].(float64) < 0 {
			t.Fatalf("event %d is %v", i, c)
		}
		if _, hasError := fields["error"]; hasError {
			t.Fatalf("event %d has an error: %v", i, c)
		}
		if fields["args"] != want[i].args {
			t.Fatalf("event %d args %q, want %q", i, fields["args"], want[i].args)
		}
	}
}

// contract: endpoint.record.failure-names-the-error
func TestAFailedEndpointRequestIsAWarningWithItsErrorText(t *testing.T) {
	log := support.UseEventLog(t)
	_, address, _, _ := servePage(t)
	conn := dial(t, address)
	reply := call(t, conn, 1, "status.get", map[string]any{"window": "absent", "name": "core.layout"})
	if reply.Error == nil {
		t.Fatalf("status.get of an absent window succeeded: %+v", reply)
	}
	calls := endpointCalls(t, log)
	if len(calls) != 1 {
		t.Fatalf("%d events host.endpoint.call, want 1: %v", len(calls), calls)
	}
	fields := calls[0]["fields"].(map[string]any)
	if calls[0]["level"] != "warn" || fields["name"] != "status.get" || fields["ok"] != false || fields["error"] != fmt.Sprintf("%d: %s", reply.Error.Code, reply.Error.Message) {
		t.Fatalf("event %v, reply error %+v", calls[0], reply.Error)
	}
}

// contract: endpoint.record.designed-refusal-is-info
func TestTheRefusalOfAProcessOfNoSurfaceIsInfoWithItsReason(t *testing.T) {
	log := support.UseEventLog(t)
	_, address, _, page := servePage(t)
	refused := "process 1 is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface"
	page.processSurface = &caseProcessSurface{Refused: &refused}
	conn := dial(t, address)
	refusal := call(t, conn, 1, "agent.surface", nil)
	if refusal.Error == nil || refusal.Error.Code != 1014 {
		t.Fatalf("agent.surface of a process of no surface answered %+v", refusal)
	}
	failure := call(t, conn, 2, "status.get", map[string]any{"window": "absent", "name": "core.layout"})
	if failure.Error == nil {
		t.Fatalf("status.get of an absent window succeeded: %+v", failure)
	}
	calls := endpointCalls(t, log)
	if len(calls) != 2 {
		t.Fatalf("%d events host.endpoint.call, want 2: %v", len(calls), calls)
	}
	fields := calls[0]["fields"].(map[string]any)
	if calls[0]["level"] != "info" || fields["name"] != "agent.surface" || fields["ok"] != false || fields["reason"] != "process-of-no-surface" ||
		fields["error"] != "1014: "+refused {
		t.Fatalf("the refusal of agent.surface is %v, want info with the reason process-of-no-surface", calls[0])
	}
	// Another failure keeps the level warn and has no reason.
	fields = calls[1]["fields"].(map[string]any)
	if _, has := fields["reason"]; calls[1]["level"] != "warn" || has {
		t.Fatalf("the failure of status.get is %v, want warn without a reason", calls[1])
	}
}

// contract: endpoint.record.refusal-of-the-request-is-info
func TestARefusalOfTheRequestItselfIsInfoWithItsReason(t *testing.T) {
	log := support.UseEventLog(t)
	unregistered := pageExchange("status.get", `{"name":"probe.state"}`, `null`)
	unregistered.reply = casePageReply{Error: &host.RPCError{Code: 1002, Message: "status probe.state is not registered"}}
	_, address, _, _ := servePage(t, unregistered)
	conn := dial(t, address)
	requests := []struct {
		params map[string]any
		code   int
		reason string
		level  string
	}{
		{map[string]any{"window": "main", "name": "probe.state"}, 1002, "not-registered", "info"},
		{map[string]any{"window": "main", "name": "host.nosuch"}, 1001, "unknown-name", "info"},
		{map[string]any{"window": "main"}, -32602, "invalid-params", "info"},
		// A window that does not exist, or the end of the document that owns a name, can be a failure of the application.
		{map[string]any{"window": "absent", "name": "core.layout"}, 1003, "", "warn"},
	}
	for i, request := range requests {
		reply := call(t, conn, i+1, "status.get", request.params)
		if reply.Error == nil || reply.Error.Code != request.code {
			t.Fatalf("status.get %v answered %+v, want the error %d", request.params, reply, request.code)
		}
	}
	calls := endpointCalls(t, log)
	if len(calls) != len(requests) {
		t.Fatalf("%d events host.endpoint.call, want %d: %v", len(calls), len(requests), calls)
	}
	for i, request := range requests {
		fields := calls[i]["fields"].(map[string]any)
		reason, has := fields["reason"]
		if calls[i]["level"] != request.level || fields["ok"] != false || (request.reason == "" && has) || (request.reason != "" && reason != request.reason) {
			t.Fatalf("the refusal %d of status.get %v is %v, want %s with the reason %q", request.code, request.params, calls[i], request.level, request.reason)
		}
	}
}

// contract: endpoint.record.arguments-are-cut-before-copying
func TestTheArgumentsOfAnEndpointEventAreCutAtTheBound(t *testing.T) {
	log := support.UseEventLog(t)
	// Multi-byte characters put the bound inside a character.
	name := "core." + strings.Repeat("é", 3000)
	_, address, _, _ := servePage(t)
	conn := dial(t, address)
	call(t, conn, 1, "status.get", map[string]any{"window": "main", "name": name})
	calls := endpointCalls(t, log)
	if len(calls) != 1 {
		t.Fatalf("%d events host.endpoint.call, want 1", len(calls))
	}
	fields := calls[0]["fields"].(map[string]any)
	args := fields["args"].(string)
	if len(args) > host.CallTextBytes || len(args) < host.CallTextBytes-3 || fields["truncated"] != true {
		t.Fatalf("args of %d bytes, truncated %v; want at most %d bytes and true", len(args), fields["truncated"], host.CallTextBytes)
	}
}

// contract: endpoint.record.end-is-an-event
func TestTheEndOfAConnectionIsAnEventAfterTheUnwatchOfItsWatch(t *testing.T) {
	log := support.UseEventLog(t)
	_, address, _, page := servePage(t,
		pageExchange("status.watch", `{"name":"core.layout"}`, `null`),
		pageExchange("status.unwatch", `{"name":"core.layout"}`, `null`))
	conn := dial(t, address)
	call(t, conn, 1, "status.watch", map[string]any{"window": "main", "name": "core.layout"})
	_ = conn.Close()
	// The release of the watch is answered at once by the case page, so the end is stored well within the bound.
	ends := support.AwaitEvents(t, log, "host.endpoint.end", 1, 10*time.Second)
	page.mu.Lock()
	sent := page.next
	page.mu.Unlock()
	if sent != 2 {
		t.Fatalf("the end was stored after %d of the 2 calls of the page", sent)
	}
	if len(ends) != 1 || ends[0]["layer"] != "host" || ends[0]["level"] != "debug" ||
		fmt.Sprint(ends[0]["fields"]) != "map[failed:0 subscriptions:1]" {
		t.Fatalf("the events host.endpoint.end are %v", ends)
	}
}

// contract: endpoint.record.failed-release-is-counted
func TestAFailedReleaseOfAClosedConnectionIsCountedAndAnErrorRecord(t *testing.T) {
	log := support.UseEventLog(t)
	refused := pageExchange("status.unwatch", `{"name":"core.layout"}`, ``)
	refused.reply = casePageReply{Error: &host.RPCError{Code: 1002, Message: "the page refused the release"}}
	_, address, _, _ := servePage(t, pageExchange("status.watch", `{"name":"core.layout"}`, `null`), refused)
	conn := dial(t, address)
	call(t, conn, 1, "status.watch", map[string]any{"window": "main", "name": "core.layout"})
	_ = conn.Close()
	ends := support.AwaitEvents(t, log, "host.endpoint.end", 1, 10*time.Second)
	if len(ends) != 1 || fmt.Sprint(ends[0]["fields"]) != "map[failed:1 subscriptions:0]" {
		t.Fatalf("the events host.endpoint.end are %v", ends)
	}
	var releases []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if fields, ok := event["fields"].(map[string]any); ok && event["event"] == "host.record.error" && fields["where"] == "endpoint release" {
			releases = append(releases, fields)
		}
	}
	if len(releases) != 1 || releases[0]["text"] != "core.layout on main: 1002: the page refused the release" {
		t.Fatalf("the error records of the place endpoint release are %v", releases)
	}
}

// contract: endpoint.record.unanswered-request-is-an-error
func TestAWindowRequestWithoutAResultAfterTheBoundIsAnErrorRecord(t *testing.T) {
	log := support.UseEventLog(t)
	_, address, _, page := servePage(t, heldPageExchange("status.watch", `{"name":"core.layout"}`, `null`),
		pageExchange("status.unwatch", `{"name":"core.layout"}`, `null`))
	conn := dial(t, address)
	send(t, conn, map[string]any{"jsonrpc": "2.0", "id": 1, "method": "status.watch", "params": map[string]any{"window": "main", "name": "core.layout"}})
	if !page.awaitCall() {
		t.Fatal("the page received no status.watch")
	}
	// The record comes at the bound of 10 seconds after the request; the wait ends a case whose record does not come.
	records := support.AwaitEvents(t, log, "host.record.error", 1, 20*time.Second)
	fields := records[0]["fields"].(map[string]any)
	if fields["where"] != "endpoint window request" || fields["text"] != "status.watch on main is in progress after 10s" {
		t.Fatalf("the error records are %v", records)
	}
	if err := page.release(); err != nil {
		t.Fatal(err)
	}
	if got := receiveInTurn(t, conn); got.Error != nil || string(got.Result) != "null" {
		t.Fatalf("the watch answered %+v after the record, want null", got)
	}
}
