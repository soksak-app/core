// The screen watches of the owner of an owned session, as the page-wire case owned-sessions-screen states them for the main page
// (docs/spec/persistent-services.md#owned-session-messages, docs/spec/plugins.md#owned-sessions): a watch of an unknown session and of a
// session of another owner is refused before any request, the first watch registers at the sidecar and the last stop releases, each
// session.screen of the owner notifies the watches, an invalid, unknown or foreign event is failed and notifies nothing, the connection
// notice registers again, an error reply refuses the watch, and the end of the session ends its watches without a request.
package workbench_test

import (
	"context"
	"encoding/json"
	"slices"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// screenWatcher counts the notifications of a watch and the end of its session.
type screenWatcher struct{ notified, ended int }

func (w *screenWatcher) notify() { w.notified++ }
func (w *screenWatcher) end()    { w.ended++ }

// watchScreen starts a watch of caller on session, runs the steps it posted, and returns its stop function and its failure.
func (f *ownedFixture) watchScreen(caller, session string, w *screenWatcher) (func(done func()), error) {
	f.t.Helper()
	var stop func(done func())
	var got error
	answered := false
	f.sessions.WatchScreen(caller, session, w.notify, w.end, func(s func(done func()), err error) { stop, got, answered = s, err, true })
	f.pending.drain(f.t)
	if !answered {
		f.t.Fatal("the watch did not answer")
	}
	return stop, got
}

// stopScreen runs stop and the steps it posted, and fails when the release does not answer.
func (f *ownedFixture) stopScreen(stop func(done func())) {
	f.t.Helper()
	done := false
	stop(func() { done = true })
	f.pending.drain(f.t)
	if !done {
		f.t.Fatal("the stop did not answer")
	}
}

// watchBodies returns the watch requests that the window sent, as {session, enabled} pairs in order.
func (f *ownedFixture) watchBodies() []string {
	var bodies []string
	for _, send := range f.host.sent() {
		if send.body["operation"] == "watch" {
			bodies = append(bodies, send.surface+" "+send.body["session"].(string)+" "+map[bool]string{true: "true", false: "false"}[send.body["enabled"].(bool)])
		}
	}
	return bodies
}

func TestScreenWatchesFollowTheScreenOfAnOwnedSession(t *testing.T) {
	f := newOwnedFixture(t)
	openFixtureSession(t, f)
	f.host.reply = func(op string, body map[string]any) map[string]any {
		if op == "open" {
			return map[string]any{"session": "s-2", "creation": body["session"].(map[string]any)["creation"]}
		}
		if body["session"] == "s-2" {
			return map[string]any{"error": "watch requires boolean enabled"}
		}
		return map[string]any{"session": body["session"], "watching": body["enabled"]}
	}
	if _, err := f.open("other-tab", "terminal", `{}`, cardSize); err != nil {
		t.Fatalf("open of the other owner: %v", err)
	}
	// Refusals before any request.
	if _, err := f.watchScreen("owner-tab", "s-9", &screenWatcher{}); err == nil || err.Error() != "session s-9 is not open" {
		t.Fatalf("watch of an unknown session = %v", err)
	}
	if _, err := f.watchScreen("owner-tab", "s-2", &screenWatcher{}); err == nil || err.Error() != "session s-2 is owned by other-tab" {
		t.Fatalf("watch of another owner's session = %v", err)
	}
	equal(t, f.watchBodies(), []string(nil))
	// The first watch registers; the second sends nothing.
	a, b := &screenWatcher{}, &screenWatcher{}
	stopA, err := f.watchScreen("owner-tab", "s-1", a)
	if err != nil {
		t.Fatal(err)
	}
	stopB, err := f.watchScreen("owner-tab", "s-1", b)
	if err != nil {
		t.Fatal(err)
	}
	equal(t, f.watchBodies(), []string{"owner-tab s-1 true"})
	// Invalid, unknown and foreign events notify nothing; the event of the owner notifies each watch.
	f.surfaceMessage("owner-tab", `{"event":"session.screen","session":""}`)
	f.surfaceMessage("owner-tab", `{"event":"session.screen","session":"s-9"}`)
	f.surfaceMessage("other-tab", `{"event":"session.screen","session":"s-1"}`)
	equal(t, []int{a.notified, b.notified}, []int{0, 0})
	equal(t, f.failures, []string{
		"core.session.screen: invalid session.screen body: session",
		"core.session.screen s-9: session s-9 is not open",
		"core.session.screen s-1: surface other-tab does not own session s-1",
	})
	f.surfaceMessage("owner-tab", `{"event":"session.screen","session":"s-1"}`)
	equal(t, []int{a.notified, b.notified}, []int{1, 1})
	// The connection notice registers again; the last stop releases; a new watch registers once more.
	f.surfaceMessage("owner-tab", `{"event":"connection","connected":true}`)
	f.pending.drain(t)
	f.stopScreen(stopA)
	equal(t, f.watchBodies(), []string{"owner-tab s-1 true", "owner-tab s-1 true"})
	f.stopScreen(stopB)
	c := &screenWatcher{}
	if _, err := f.watchScreen("owner-tab", "s-1", c); err != nil {
		t.Fatal(err)
	}
	equal(t, f.watchBodies(), []string{"owner-tab s-1 true", "owner-tab s-1 true", "owner-tab s-1 false", "owner-tab s-1 true"})
	f.surfaceMessage("owner-tab", `{"event":"session.screen","session":"s-1"}`)
	equal(t, []int{a.notified, b.notified, c.notified}, []int{1, 1, 1})
	// An error reply refuses the watch.
	if _, err := f.watchScreen("other-tab", "s-2", &screenWatcher{}); err == nil || err.Error() != "runtime.session.watch: watch requires boolean enabled" {
		t.Fatalf("watch with an error reply = %v", err)
	}
	equal(t, len(f.watchBodies()), 5)
	// The end of the session ends the watch without a request.
	f.surfaceMessage("owner-tab", `{"event":"session.ended","session":"s-1","reason":"ended"}`)
	equal(t, *c, screenWatcher{notified: 1, ended: 1})
	f.surfaceMessage("owner-tab", `{"event":"session.screen","session":"s-1"}`)
	equal(t, *c, screenWatcher{notified: 1, ended: 1})
	equal(t, len(f.watchBodies()), 5)
}

// A view of the owner watches the screen of its session through the view calls: each session.screen reaches it as the view event
// session.screen with {session}, changes while one event is delivered are one more event, and the unwatch ends the watch and its
// registration (docs/spec/plugins.md#owned-sessions).
func TestTheViewOfTheOwnerReceivesTheScreenEventsOfItsSession(t *testing.T) {
	var mu sync.Mutex
	var replies, events []map[string]any
	gate := make(chan struct{})
	record := func(list *[]map[string]any, hold bool) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			var value map[string]any
			if err := json.Unmarshal(argument, &value); err != nil {
				return nil, err
			}
			mu.Lock()
			*list = append(*list, value)
			first := len(*list) == 1
			mu.Unlock()
			if hold && first {
				<-gate
			}
			return nil, nil
		}
	}
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		if op == "open" {
			return map[string]any{"session": "s-1", "creation": body["session"].(map[string]any)["creation"]}
		}
		return map[string]any{"session": body["session"], "watching": body["enabled"]}
	}}
	extra := owned.table()
	extra["viewReply"] = record(&replies, false)
	extra["viewEvent"] = record(&events, true)
	f := newTabShell(t, &storedHost{installed: sessionPlugins, extra: extra, projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term")))}})
	f.open(t)
	f.shell.Registry().RunLaterOn("core.session.open", json.RawMessage(`{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2}}`),
		"tab-owner", func(any, error) {})
	f.settle()
	call := func(id int, command string) map[string]any {
		t.Helper()
		f.shell.Event("view-call", []any{map[string]any{"surface": "tab-owner", "plugin": "term", "generation": 1, "id": id, "command": command, "params": map[string]any{"session": "s-1"}}})
		f.settle()
		mu.Lock()
		defer mu.Unlock()
		if len(replies) == 0 || replies[len(replies)-1]["id"] != float64(id) {
			t.Fatalf("view call %s has no reply: %v", command, replies)
		}
		return replies[len(replies)-1]
	}
	watches := func() []any {
		var enabled []any
		for _, send := range append(owned.sent(), viewSendsOf(owned)...) {
			if send.body["operation"] == "watch" {
				enabled = append(enabled, send.body["enabled"])
			}
		}
		return enabled
	}
	if reply := call(5, "runtime.session.watch"); reply["error"] != nil {
		t.Fatalf("the watch answered %v", reply)
	}
	if reply := call(6, "runtime.session.watch"); reply["error"] != nil {
		t.Fatalf("the second watch answered %v", reply)
	}
	equal(t, watches(), []any{true})
	screen := func() {
		f.shell.Event("sidecar-message", []any{map[string]any{"sidecar": sessionSidecar, "surface": "tab-owner", "body": map[string]any{"event": "session.screen", "session": "s-1"}}})
	}
	// The first event waits for its delivery while two more changes arrive: they are one more event.
	screen()
	screen()
	screen()
	close(gate)
	f.settle()
	mu.Lock()
	delivered := slices.Clone(events)
	mu.Unlock()
	equal(t, len(delivered), 2)
	for _, event := range delivered {
		equal(t, event["event"], "session.screen")
		equal(t, event["data"], map[string]any{"session": "s-1"})
	}
	if reply := call(7, "runtime.session.unwatch"); reply["error"] != nil {
		t.Fatalf("the unwatch answered %v", reply)
	}
	equal(t, watches(), []any{true, false})
	screen()
	f.settle()
	mu.Lock()
	equal(t, len(events), 2)
	mu.Unlock()
}

// viewSendsOf returns the requests that a mounted view sent, as the window sends them.
func viewSendsOf(h *ownedHost) []ownedSend {
	var sends []ownedSend
	for _, send := range h.viewSent() {
		sends = append(sends, send.ownedSend)
	}
	return sends
}
