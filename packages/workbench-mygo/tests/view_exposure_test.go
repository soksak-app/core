// A request of the endpoint for a name of a view: the registration of the view, the forward through the host and the answer of the
// view, on a shell of the native workbench (docs/spec/exposure.md#relay, docs/spec/native-surfaces.md#view-surfaces).
package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// viewRelay is the host side of a window: exposureRegister announces the registration, exposureForward emits the request with its
// surface and returns the reply that the surface sends, and the requests of the page wait for it.
type viewRelay struct {
	stored *surfaceHost
	f      *shellFixture
	t      *testing.T
	mu     sync.Mutex
	// next numbers the forwards, open holds the forwards that wait, and answers the replies of the main page by request id.
	next     uint64
	open     map[uint64]*mailbox[map[string]any]
	answers  map[float64]map[string]any
	requests []map[string]any
	pushed   []map[string]any
	changed  []string
	// post is the reply of viewRequest.
	post func(request map[string]any) (any, error)
}

func newViewRelay(t *testing.T) *viewRelay {
	t.Helper()
	return newViewRelayOn(t, &surfaceHost{})
}

func newViewRelayOn(t *testing.T, stored *surfaceHost) *viewRelay {
	t.Helper()
	return newViewRelayWith(t, stored, installedDocument)
}

// newViewRelayWith is a relay whose window reads the installed plugins of document.
func newViewRelayWith(t *testing.T, stored *surfaceHost, document string) *viewRelay {
	t.Helper()
	r := &viewRelay{t: t, stored: stored, open: map[uint64]*mailbox[map[string]any]{}, answers: map[float64]map[string]any{},
		post: func(map[string]any) (any, error) { return nil, nil }}
	read := func(argument json.RawMessage) map[string]any {
		var value map[string]any
		if err := json.Unmarshal(argument, &value); err != nil {
			t.Error(err)
		}
		return value
	}
	r.stored.calls = map[string]workbench.HostCall{
		"exposureRegister": func(_ context.Context, argument json.RawMessage) (any, error) {
			r.emit("exposure-registered", read(argument))
			return nil, nil
		},
		"exposureForward": func(_ context.Context, argument json.RawMessage) (any, error) {
			request := read(argument)
			r.mu.Lock()
			r.next++
			id := r.next
			reply := newMailbox[map[string]any]()
			r.open[id] = reply
			r.mu.Unlock()
			r.emit("exposure-request", map[string]any{"id": id, "surface": request["surface"], "method": request["method"], "params": request["params"]})
			return reply.take(), nil
		},
		"exposureReply": func(_ context.Context, argument json.RawMessage) (any, error) {
			reply := read(argument)
			r.mu.Lock()
			defer r.mu.Unlock()
			if reply["surface"] == nil {
				r.answers[reply["id"].(float64)] = reply
				activity.wake()
				return nil, nil
			}
			open := r.open[uint64(reply["id"].(float64))]
			if open == nil {
				return nil, errors.New("the reply has no request")
			}
			delete(r.open, uint64(reply["id"].(float64)))
			open.put(reply)
			return nil, nil
		},
		"exposureChanged": func(_ context.Context, argument json.RawMessage) (any, error) {
			r.mu.Lock()
			defer r.mu.Unlock()
			r.changed = append(r.changed, string(argument))
			return nil, nil
		},
		"viewRequest": func(_ context.Context, argument json.RawMessage) (any, error) {
			request := read(argument)
			r.mu.Lock()
			r.requests = append(r.requests, request)
			post := r.post
			r.mu.Unlock()
			// The recorded request is a state change that the waits of the test judge, so it wakes them as a change of activity does.
			activity.wake()
			return post(request)
		},
		"viewEvent": func(_ context.Context, argument json.RawMessage) (any, error) {
			r.mu.Lock()
			defer r.mu.Unlock()
			r.pushed = append(r.pushed, read(argument))
			return nil, nil
		},
	}
	r.f = surfaceShellOn(t, document, r.stored)
	return r
}

func (r *viewRelay) emit(name string, data map[string]any) {
	r.f.pending.post(func() { r.f.shell.Event(name, []any{data}) })
}

// surface returns a surface of the terminal plugin.
func (r *viewRelay) surface() string {
	r.t.Helper()
	for id, surface := range r.stored.lastSurfaces(r.t) {
		if surface["plugin"] == "textprobe" {
			return id
		}
	}
	r.t.Fatal("no surface of the textprobe plugin")
	return ""
}

// call makes a view call and fails when it is refused.
func (r *viewRelay) call(surface, command string, params any) any {
	r.t.Helper()
	reply := viewCall(r.t, r.f, r.stored, surface, command, params)
	if reply["error"] != nil {
		r.t.Fatalf("view call %s: %v", command, reply["error"])
	}
	return reply["result"]
}

// ask delivers a request of the endpoint.
func (r *viewRelay) ask(id int, method, params string) {
	r.emit("exposure-request", map[string]any{"id": id, "method": method, "params": json.RawMessage(params)})
}

// answer waits for the reply of the main page to request id.
func (r *viewRelay) answer(id int) map[string]any {
	r.t.Helper()
	var reply map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		reply = r.answers[float64(id)]
		return reply != nil
	})
	return reply
}

// request waits for command request number n of the views.
func (r *viewRelay) request(n int) map[string]any {
	r.t.Helper()
	var request map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		if len(r.requests) <= n {
			return false
		}
		request = r.requests[n]
		return true
	})
	return request
}

func TestACommandOfAViewRunsInThatView(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {"data": "ls\r"}}`)
	request := r.request(0)
	if request["surface"] != surface || request["command"] != "textprobe.input" || request["generation"] != float64(1) ||
		!reflect.DeepEqual(request["params"], map[string]any{"data": "ls\r"}) {
		t.Fatalf("the view received %v", request)
	}
	r.emit("view-reply", map[string]any{"surface": surface, "plugin": "textprobe", "id": request["id"], "result": map[string]any{"written": 3}})
	if reply := r.answer(9); !reflect.DeepEqual(reply["result"], map[string]any{"written": float64(3)}) {
		t.Fatalf("the reply is %v", reply)
	}
}

func TestTheRegistrationOfACommandFollowsItsDeclaration(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	refused := func(name, text string) {
		t.Helper()
		reply := viewCall(t, r.f, r.stored, surface, "runtime.command.register", map[string]any{"name": name})
		failure, _ := reply["error"].(map[string]any)
		if failure == nil || failure["message"] != text {
			t.Fatalf("the reply is %v", reply)
		}
	}
	refused("textprobe.none", "surface "+surface+" registered undeclared command textprobe.none")
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	refused("textprobe.input", "command textprobe.input is already registered")
	r.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.none", "params": {}}`)
	if failure := r.answer(9)["error"].(map[string]any); failure["code"] != float64(workbench.UnknownName) {
		t.Fatalf("the reply is %v", failure)
	}
	r.ask(10, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.close", "params": {}}`)
	if failure := r.answer(10)["error"].(map[string]any); failure["code"] != float64(workbench.Unregistered) {
		t.Fatalf("the reply is %v", failure)
	}
}

func TestAFailedCommandOfAViewKeepsItsCode(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	request := r.request(0)
	r.emit("view-reply", map[string]any{"surface": surface, "plugin": "textprobe", "id": request["id"], "error": map[string]any{"code": 1002, "message": "no session"}})
	if failure := r.answer(9)["error"].(map[string]any); failure["code"] != float64(1002) || failure["message"] != "no session" {
		t.Fatalf("the reply is %v", failure)
	}
}

// A command of a view has no time limit (docs/spec/exposure.md, command `timeout`), so the registry keeps no limit to give it.
func TestTheRegistryKeepsNoTimeLimitOfACommand(t *testing.T) {
	registry := reflect.TypeOf(&workbench.Registry{})
	for _, name := range []string{"CommandTimeout"} {
		if _, present := registry.MethodByName(name); present {
			t.Errorf("the registry has the method %s, which gives a command a time limit", name)
		}
	}
}

func TestAPostOfAReplacedViewSettlesItsCommand(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.post = func(map[string]any) (any, error) {
		return map[string]any{"cancelled": true, "sourceGeneration": 1}, nil
	}
	r.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	if reply := r.answer(9); !reflect.DeepEqual(reply["result"], map[string]any{"cancelled": true, "sourceGeneration": float64(1)}) {
		t.Fatalf("the reply is %v", reply)
	}
	r.post = func(map[string]any) (any, error) { return "later", nil }
	r.ask(10, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	if failure := r.answer(10)["error"].(map[string]any); failure["message"] != "native command post returned an invalid disposition" {
		t.Fatalf("the reply is %v", failure)
	}
	r.post = func(map[string]any) (any, error) { return nil, errors.New("no document") }
	r.ask(11, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	if failure := r.answer(11)["error"].(map[string]any); failure["message"] != "no document" {
		t.Fatalf("the reply is %v", failure)
	}
}

func TestAStatusOfAViewAnswersThroughItsSubscription(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	r.ask(9, "status.get", `{"name": "textprobe.screen"}`)
	var pushed map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		if len(r.pushed) == 0 {
			return false
		}
		pushed = r.pushed[0]
		return true
	})
	data := pushed["data"].(map[string]any)
	if pushed["event"] != "exposure-request" || pushed["surface"] != surface || data["method"] != "status.get" {
		t.Fatalf("the view received %v", pushed)
	}
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": data["id"], "result": "screen"}})
	if reply := r.answer(9); reply["result"] != "screen" {
		t.Fatalf("the reply is %v", reply)
	}
}

// A request for a status that a service registered on a spec surface carries served, which the view receives as the host sent it.
// contract: view.exposure.request-reaches-the-view-with-served
func TestARequestReachesTheViewWithServed(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	params := map[string]any{"name": "textprobe.screen"}
	r.emit("exposure-request", map[string]any{"id": 5, "surface": surface, "method": "status.get", "params": params})
	r.emit("exposure-request", map[string]any{"id": 6, "surface": surface, "served": "spec-tab", "method": "status.get", "params": params})
	var served []any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		served = nil
		for _, event := range r.pushed {
			served = append(served, event["data"].(map[string]any)["served"])
		}
		return len(served) == 2
	})
	if served[0] != nil || served[1] != "spec-tab" {
		t.Fatalf("the view received served %v, want it only with the request that carries it", served)
	}
}

func TestAWatchedStatusOfAViewReachesTheHost(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	r.ask(9, "status.watch", `{"name": "textprobe.screen"}`)
	var id any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		if len(r.pushed) == 0 {
			return false
		}
		id = r.pushed[0]["data"].(map[string]any)["id"]
		return true
	})
	changed := map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.screen", "value": "one", "version": 1}}
	r.call(surface, "runtime.native.call", changed)
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": id}})
	r.answer(9)
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		return len(r.changed) == 1
	})
	if got := r.changed[0]; got != `{"name":"textprobe.screen","value":"one"}` {
		t.Fatalf("the host received %s", got)
	}
	reply := viewCall(t, r.f, r.stored, surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.screen", "value": "one", "version": 0}})
	if failure, _ := reply["error"].(map[string]any); failure == nil || !strings.Contains(failure["message"].(string), "positive integer version") {
		t.Fatalf("the reply is %v", reply)
	}
}

func TestARequestForAViewWithoutASubscriptionIsRefused(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	r.ask(9, "status.get", `{"name": "textprobe.screen"}`)
	if failure := r.answer(9)["error"].(map[string]any); failure["code"] != float64(workbench.Gone) {
		t.Fatalf("the reply is %v", failure)
	}
}

func TestAViewRunsACommandThatItRegistered(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": 6, "command": "textprobe.input", "params": map[string]any{"data": "x"}}})
	request := r.request(0)
	if request["surface"] != surface || request["command"] != "textprobe.input" {
		t.Fatalf("the view received %v", request)
	}
	r.emit("view-reply", map[string]any{"surface": surface, "plugin": "textprobe", "id": request["id"], "result": "done"})
	r.f.until(func() bool {
		for _, reply := range r.stored.replies {
			if reply["id"] == float64(6) {
				return reply["result"] == "done"
			}
		}
		return false
	})
}

func TestAClosedSurfaceLeavesTheChoice(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.emit("exposure-registered", map[string]any{"surface": surface, "closed": true})
	r.f.settle()
	r.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	if failure := r.answer(9)["error"].(map[string]any); failure["code"] != float64(workbench.Unregistered) {
		t.Fatalf("the reply is %v", failure)
	}
}

func TestAViewFollowsAStatusOfItsPlugin(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	reply := viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "boxprobe.page"})
	if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != "view call runtime.status.watch boxprobe.page is neither a core status nor a status of textprobe or of its dependencies" {
		t.Fatalf("the reply is %v", reply)
	}
	reply = viewCall(t, r.f, r.stored, surface, "runtime.status.watch", map[string]any{"name": "textprobe.screen", "surface": "tab-none"})
	if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != "view call runtime.status.watch surface tab-none is not a surface of textprobe" {
		t.Fatalf("the reply is %v", reply)
	}
	r.call(surface, "runtime.status.watch", map[string]any{"name": "textprobe.screen", "surface": surface})
	var id any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		if len(r.pushed) == 0 {
			return false
		}
		id = r.pushed[0]["data"].(map[string]any)["id"]
		return true
	})
	r.call(surface, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": id}})
	r.call(surface, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": "textprobe.screen", "value": "one", "version": 1}})
	var status map[string]any
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		for _, pushed := range r.pushed {
			if pushed["event"] == "status" {
				status = pushed["data"].(map[string]any)
				return true
			}
		}
		return false
	})
	if !reflect.DeepEqual(status, map[string]any{"name": "textprobe.screen", "surface": surface, "value": "one"}) {
		t.Fatalf("the view received %v", status)
	}
	r.call(surface, "runtime.status.unwatch", map[string]any{"name": "textprobe.screen", "surface": surface})
	r.f.until(func() bool {
		r.mu.Lock()
		defer r.mu.Unlock()
		last := r.pushed[len(r.pushed)-1]
		return last["data"].(map[string]any)["method"] == "status.unwatch"
	})
}

func TestARightClickInAViewOpensTheMenuOfItsPlugin(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	if answer := r.call(surface, "surface.menu", map[string]any{"x": 10, "y": 20}); answer != true {
		t.Fatalf("the view call answered %v", answer)
	}
	menu := r.f.menu()
	if menu.Title != "터미널" || !slices.Equal(menu.keys(), []string{"textprobe.close"}) {
		t.Fatalf("the menu is %+v", menu)
	}
}

func TestTheSurfaceStatusListsWhatTheViewRegistered(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	exposes := func() []any {
		value, err := r.f.shell.Registry().Read("core.surfaces")
		if err != nil {
			t.Fatal(err)
		}
		encoded, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		var surfaces []map[string]any
		if err := json.Unmarshal(encoded, &surfaces); err != nil {
			t.Fatal(err)
		}
		for _, entry := range surfaces {
			if entry["surface"] == surface {
				return entry["exposes"].([]any)
			}
		}
		t.Fatalf("no surface %s in %v", surface, surfaces)
		return nil
	}
	if listed := exposes(); len(listed) != 0 {
		t.Fatalf("a view that registered nothing lists %v", listed)
	}
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	r.f.until(func() bool { return len(exposes()) == 1 })
	if listed := exposes(); !reflect.DeepEqual(listed, []any{"command textprobe.input"}) {
		t.Fatalf("the view lists %v", listed)
	}
}

// The view of a surface makes its surface ready with its first call, so a watch of core.surfaces receives what status.get reads
// without a frame.
func TestAStartedViewReachesAWatchWithoutAFrame(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	var last string
	watch := []byte(`{"name": "core.surfaces"}`)
	if _, err := r.f.shell.Registry().Answer("status.watch", watch, func(_ string, value any) {
		encoded, err := json.Marshal(value)
		if err != nil {
			t.Error(err)
		}
		last = string(encoded)
	}); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(last, `"phase":"ready"`) {
		t.Fatalf("a surface without a view is ready: %s", last)
	}
	r.emit("view-call", map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": 5, "cancel": true})
	r.f.pending.drain(t)
	value, err := r.f.shell.Registry().Read("core.surfaces")
	if err != nil {
		t.Fatal(err)
	}
	read, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(read), `"phase":"ready"`) {
		t.Fatalf("status.get reads %s", read)
	}
	if last != string(read) {
		t.Fatalf("the watch holds %s and status.get reads %s", last, read)
	}
}

func TestARegistrationReachesAWatchWithoutAFrame(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	var last string
	watch := []byte(`{"name": "core.surfaces"}`)
	if _, err := r.f.shell.Registry().Answer("status.watch", watch, func(_ string, value any) {
		encoded, err := json.Marshal(value)
		if err != nil {
			t.Error(err)
		}
		last = string(encoded)
	}); err != nil {
		t.Fatal(err)
	}
	r.emit("exposure-registered", map[string]any{"surface": surface, "kind": "command", "name": "textprobe.input"})
	r.f.pending.drain(t)
	if !strings.Contains(last, "command textprobe.input") {
		t.Fatalf("the watch holds %s", last)
	}
}

// A page that starts anew in a surface holds nothing of the page before it, also when the end of that page arrives after its first
// call: it registers the same command again, and the late end leaves its registration.
func TestANewDocumentOfASurfaceRegistersItsCommandsAgain(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	register := func(generation, id int) map[string]any {
		t.Helper()
		r.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": generation, "id": id,
			"command": "runtime.command.register", "params": map[string]any{"name": "textprobe.input"}}})
		r.f.settle()
		for _, reply := range r.stored.replies {
			if reply["id"] == float64(id) && reply["generation"] == float64(generation) {
				return reply
			}
		}
		t.Fatalf("the call %d has no reply", id)
		return nil
	}
	if reply := register(1, 21); reply["error"] != nil {
		t.Fatalf("the first document: %v", reply["error"])
	}
	if reply := register(2, 22); reply["error"] != nil {
		t.Fatalf("the second document: %v", reply["error"])
	}
	r.f.shell.Event("view-process-ended", []any{map[string]any{"surface": surface, "generation": 1}})
	r.f.settle()
	if reply := register(2, 23); reply["error"] == nil {
		t.Fatal("the second document registered its command twice")
	}
}

// The registrations of a view belong to its document: when its process ends, core.surfaces lists none of them and a request for them
// is not forwarded to the view, until the next document registers its own, as unregisterSurface of packages/workbench/exposure.js
// does on view-process-ended. A check that waits for the registrations of a restarted view then reaches the view after it subscribed.
func TestTheRegistrationsOfAViewEndWithItsProcess(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	exposes := func() []string {
		t.Helper()
		value, err := r.f.shell.Registry().Read("core.surfaces")
		if err != nil {
			t.Fatal(err)
		}
		encoded, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		var surfaces []struct {
			Surface string   `json:"surface"`
			Exposes []string `json:"exposes"`
		}
		if err := json.Unmarshal(encoded, &surfaces); err != nil {
			t.Fatal(err)
		}
		for _, entry := range surfaces {
			if entry.Surface == surface {
				return entry.Exposes
			}
		}
		t.Fatalf("no surface %s in core.surfaces", surface)
		return nil
	}
	r.call(surface, "runtime.native.on", map[string]any{"name": "exposure-request"})
	r.call(surface, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}})
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.input"})
	if listed := exposes(); !reflect.DeepEqual(listed, []string{"command textprobe.input", "status textprobe.screen"}) {
		t.Fatalf("the view lists %v", listed)
	}
	r.f.shell.Event("view-process-ended", []any{map[string]any{"surface": surface, "generation": 1}})
	r.f.settle()
	if listed := exposes(); len(listed) != 0 {
		t.Fatalf("the ended view still lists %v", listed)
	}
	r.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 2, "id": 31,
		"command": "runtime.native.call", "params": map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "textprobe.screen"}}}})
	r.f.settle()
	reply := r.stored.replies[len(r.stored.replies)-1]
	if reply["id"] != float64(31) || reply["generation"] != float64(2) || reply["error"] != nil {
		t.Fatalf("the next document could not register: %v", reply)
	}
	if listed := exposes(); !reflect.DeepEqual(listed, []string{"status textprobe.screen"}) {
		t.Fatalf("the next document lists %v", listed)
	}
}

func TestAViewCreatedAgainPlacesAboveTheRevisionsOfItsSurface(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	place := map[string]any{"regions": []any{}, "overlays": []any{}}
	r.call(surface, "composition.place", place)
	r.call(surface, "composition.place", place)
	r.f.shell.Event("view-process-ended", []any{map[string]any{"surface": surface, "generation": 1}})
	r.f.settle()
	r.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 2, "id": 31,
		"command": "composition.place", "params": place}})
	r.f.settle()
	reply := r.stored.replies[len(r.stored.replies)-1]
	if reply["id"] != float64(31) || reply["generation"] != float64(2) || reply["error"] != nil {
		t.Fatalf("the view created again could not place: %v", reply)
	}
	var revisions []float64
	r.stored.hostNameMu.Lock()
	defer r.stored.hostNameMu.Unlock()
	for _, call := range r.stored.hostName {
		argument, ok := strings.CutPrefix(call, "compositionPlace ")
		if !ok {
			continue
		}
		var request struct {
			Revision float64 `json:"revision"`
		}
		if err := json.Unmarshal([]byte(argument), &request); err != nil {
			t.Fatal(err)
		}
		revisions = append(revisions, request.Revision)
	}
	if !reflect.DeepEqual(revisions, []float64{1, 2, 3}) {
		t.Fatalf("the surface placed the revisions %v", revisions)
	}
}
