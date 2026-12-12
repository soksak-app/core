// A tab of core.layout.apply whose params name an owned session shows that session, as a tab of core.layout.open does
// (docs/spec/plugins.md#owned-sessions): the session must be open, and the new tab becomes the showing tab of core.sessions.
package workbench_test

import (
	"context"
	"encoding/json"
	"strconv"
	"strings"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// sessionPlugins holds the plugin term, which declares sessions and one sidecar, and whose tabs take the session in their params.
const sessionPlugins = `{"plugins": [
	{"id": "term", "package": "@scope/plugin-term", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "term", "name": "Term", "description": "term", "mark": "t", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}, "params": {"type": "object", "properties": {"session": {"type": "string"}}}},
		"dependencies": {"` + sessionSidecar + `": "1.0.0"}, "sessions": true}}
]}`

// sessionApplyShell is a window with the card main holding the owner tab tab-owner of term, and the session s-1 that tab-owner opened.
func sessionApplyShell(t *testing.T) (*tabShell, *ownedHost) {
	t.Helper()
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		if op == "open" {
			return map[string]any{"session": "s-1", "creation": body["session"].(map[string]any)["creation"]}
		}
		return map[string]any{"session": body["session"], "size": body["size"]}
	}}
	f := newTabShell(t, &storedHost{installed: sessionPlugins, extra: owned.table(),
		projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term")))}})
	f.open(t)
	var opened any
	var failure error
	f.shell.Registry().RunLaterOn("core.session.open", json.RawMessage(`{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2}}`),
		"tab-owner", func(value any, err error) { opened, failure = value, err })
	f.settle()
	if failure != nil {
		t.Fatalf("core.session.open: %v", failure)
	}
	if text, _ := json.Marshal(opened); string(text) != `{"session":"s-1"}` {
		t.Fatalf("core.session.open answered %s", text)
	}
	return f, owned
}

func TestALayoutApplyTabThatNamesASessionShowsIt(t *testing.T) {
	f, owned := sessionApplyShell(t)
	before := len(owned.sent())
	applied, err := f.plan("core.layout.apply", `{"tree":{"direction":"row","children":[{"tabs":[{"tab":"tab-owner"}]},{"tabs":[{"plugin":"term","params":{"session":"s-1"}}]}]}}`)
	if err != nil {
		t.Fatal(err)
	}
	shown := *applied.Cards[1].Tabs[0].Tab
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"tab-owner","params":{},"plugin":"term","program":null,"session":"s-1","shownBy":"`+shown+`"}]`)
	// The showing tab gives the session the size of its card at once.
	sent := owned.sent()[before:]
	if len(sent) != 1 || sent[0].body["operation"] != "resize" || sent[0].body["session"] != "s-1" {
		t.Fatalf("the apply sent %+v, want one resize of s-1", sent)
	}
}

func TestALayoutApplyRefusesATabThatNamesASessionThatIsNotOpen(t *testing.T) {
	f, _ := sessionApplyShell(t)
	_, err := f.plan("core.layout.apply", `{"tree":{"direction":"row","children":[{"tabs":[{"tab":"tab-owner"}]},{"tabs":[{"plugin":"term","params":{"session":"s-9"}}]}]}}`)
	if err == nil || !strings.Contains(err.Error(), "session s-9 is not open") {
		t.Fatalf("the apply answered %v, want the refusal of s-9", err)
	}
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"tab-owner","params":{},"plugin":"term","program":null,"session":"s-1","shownBy":null}]`)
}

// A card that has no measured frame, such as a card that a fullscreen card hides, gives the session that its tab shows no size and
// raises no error; the session takes the size of the card when the card has a measured frame again (docs/spec/plugins.md#owned-sessions).
func TestACardWithoutAMeasuredFrameSendsNoSizeAndRaisesNoError(t *testing.T) {
	f, owned := sessionApplyShell(t)
	applied, err := f.plan("core.layout.apply", `{"tree":{"direction":"row","children":[{"tabs":[{"tab":"tab-owner"}]},{"tabs":[{"plugin":"term","params":{"session":"s-1"}}]}]}}`)
	if err != nil {
		t.Fatal(err)
	}
	owner := *applied.Cards[0].Card
	before := len(owned.sent())
	f.run(t, "core.card.fullscreen", `{"card":"`+owner+`"}`)
	// The owner gives the session another size while its card is hidden, so the measured card has a size to send.
	var failure error
	f.shell.Registry().RunLaterOn("core.session.resize", json.RawMessage(`{"session":"s-1","size":{"width":100,"height":100,"scale":2}}`),
		"tab-owner", func(_ any, err error) { failure = err })
	f.settle()
	if failure != nil {
		t.Fatalf("core.session.resize: %v", failure)
	}
	before = len(owned.sent())
	for _, sent := range owned.sent()[before:] {
		t.Errorf("the hidden card sent %+v", sent.body)
	}
	for _, written := range f.host.written("workbench.record.error") {
		t.Errorf("the hidden card raised %v", written)
	}
	f.run(t, "core.card.fullscreen", `{"card":"`+owner+`"}`)
	sent := owned.sent()[before:]
	if len(sent) != 1 || sent[0].body["operation"] != "resize" {
		t.Fatalf("the measured card sent %+v, want one resize", sent)
	}
	if size := sent[0].body["size"].(map[string]any); size["width"] != applied.Cards[1].Frame.Width {
		t.Fatalf("the measured card sent the size %v, want the width %v", size, applied.Cards[1].Frame.Width)
	}
}

// resizeFromOwner runs core.session.resize of s-1 from tab-owner without a call of its view and returns the answer.
func resizeFromOwner(f *tabShell, width int) error {
	var failure error
	f.shell.Registry().RunLaterOn("core.session.resize", json.RawMessage(`{"session":"s-1","size":{"width":`+strconv.Itoa(width)+`,"height":100,"scale":2}}`),
		"tab-owner", func(_ any, err error) { failure = err })
	f.settle()
	return failure
}

// A request for an owner surface on which the host mounted a view goes through that view with the source generation that the event
// view-source-registered names, whether or not the view has called the workbench, and the host refuses no request
// (docs/spec/persistent-services.md#owned-session-messages).
func TestARequestForAMountedOwnerGoesThroughItsViewSource(t *testing.T) {
	f, owned := sessionApplyShell(t)
	owned.mount("tab-owner", 7)
	f.shell.Event("view-source-registered", []any{map[string]any{"plugin": "term", "surface": "tab-owner", "generation": 7}})
	f.settle()
	if err := resizeFromOwner(f, 100); err != nil {
		t.Fatalf("core.session.resize: %v", err)
	}
	sent := owned.viewSent()
	if len(sent) != 1 || sent[0].surface != "tab-owner" || sent[0].generation != 7 || sent[0].body["operation"] != "resize" {
		t.Fatalf("the view sent %+v, want one resize of tab-owner with generation 7", sent)
	}
	for _, written := range f.host.written("workbench.record.error") {
		t.Errorf("the request raised %v", written)
	}
	// The end of the view source sends the next request through the window.
	owned.unmount("tab-owner")
	f.shell.Event("view-source-ended", []any{map[string]any{"plugin": "term", "surface": "tab-owner", "generation": 7}})
	f.settle()
	before := len(owned.sent())
	if err := resizeFromOwner(f, 200); err != nil {
		t.Fatalf("core.session.resize after the end of the view: %v", err)
	}
	if window := owned.sent()[before:]; len(window) != 1 || window[0].body["operation"] != "resize" {
		t.Fatalf("the window sent %+v, want one resize", window)
	}
	if len(owned.viewSent()) != 1 {
		t.Fatalf("the ended view sent %+v", owned.viewSent()[1:])
	}
}

// A request for a tab whose placement has not finished waits for the mount of its view: it goes through the view with the generation of
// view-source-registered, and the host refuses no request (docs/spec/persistent-services.md#owned-session-messages).
func TestARequestBeforeTheMountOfItsOwnerWaitsForTheMount(t *testing.T) {
	var mu sync.Mutex
	var hold *gate
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": "s-2", "creation": body["session"].(map[string]any)["creation"]}
	}}
	extra := owned.table()
	extra["presentSurfaces"] = func(context.Context, json.RawMessage) (any, error) {
		mu.Lock()
		waiting := hold
		mu.Unlock()
		if waiting != nil {
			waiting.wait()
		}
		return []any{}, nil
	}
	f := newTabShell(t, &storedHost{installed: sessionPlugins, extra: extra,
		projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term")))}})
	f.open(t)
	release := newGate()
	mu.Lock()
	hold = release
	mu.Unlock()
	f.shell.Registry().RunLater("core.layout.open", json.RawMessage(`{"card":"main","side":"right","plugin":"term"}`), func(_ any, err error) {
		if err != nil {
			t.Errorf("core.layout.open: %v", err)
		}
	})
	f.settle()
	var surfaces []struct{ Surface string }
	if err := json.Unmarshal([]byte(f.status("core.surfaces")), &surfaces); err != nil {
		t.Fatal(err)
	}
	opened := ""
	for _, item := range surfaces {
		if item.Surface != "tab-owner" {
			opened = item.Surface
		}
	}
	if opened == "" {
		t.Fatalf("core.surfaces holds no opened tab: %s", f.status("core.surfaces"))
	}
	owned.mount(opened, 9)
	var session any
	var failure error
	answered := false
	f.shell.Registry().RunLaterOn("core.session.open", json.RawMessage(`{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2}}`),
		opened, func(value any, err error) { session, failure, answered = value, err, true })
	f.settle()
	if answered || len(owned.sent()) != 0 || len(owned.viewSent()) != 0 {
		t.Fatalf("the open before the mount answered %v %v and sent %+v %+v", session, failure, owned.sent(), owned.viewSent())
	}
	f.shell.Event("view-source-registered", []any{map[string]any{"plugin": "term", "surface": opened, "generation": 9}})
	f.settle()
	release.open()
	f.settle()
	if failure != nil || !answered {
		t.Fatalf("core.session.open answered %v, %v", answered, failure)
	}
	sent := owned.viewSent()
	if len(sent) != 1 || sent[0].surface != opened || sent[0].generation != 9 || sent[0].body["operation"] != "open" {
		t.Fatalf("the view sent %+v, want one open of %s with generation 9", sent, opened)
	}
}

// A restart of the window whose restored tab names a session that the service no longer holds states the session that did not
// return, records it in the log and shows no view for that tab (docs/spec/plugins.md#owned-sessions, F1190).
func TestARestartWithATabWhoseSessionEndedRecordsItAndShowsNoView(t *testing.T) {
	owned := &ownedHost{}
	stale := tab("tab-stale", "term")
	stale["params"] = map[string]any{"session": "s-missing"}
	// startFails: the start shows the error of the restored tab, which the case waits for instead of auditing the start.
	stored := &storedHost{installed: sessionPlugins, extra: owned.table(), startFails: true,
		projects: []map[string]any{gridProject(oneCard(stale))}}
	f := newTabShell(t, stored)
	records := stored.written("workbench.record.error")
	if len(records) != 1 {
		t.Fatalf("the restart wrote %d record errors, want 1: %v", len(records), records)
	}
	fields := records[0]["fields"].(map[string]any)
	equal(t, fields["where"], "restored tab tab-stale")
	equal(t, fields["text"], `the session s-missing of tab "tab-stale" ended before the restart`)
	// The drawn toast of the restored tab states the same text (docs/spec/notifications.md#toasts).
	const toast = `the session s-missing of tab "tab-stale" ended before the restart`
	if !hasStatusLabel(f.tester.ElementTree(), toast) || !f.tester.HasText(toast) {
		t.Fatalf("the frame shows no toast for %q", toast)
	}
	for _, sent := range owned.sent() {
		if sent.surface == "tab-stale" {
			t.Fatalf("the tab whose session ended was sent %+v", sent)
		}
	}
	equal(t, f.status("core.sessions"), `[]`)
}

// servicePlugins is sessionPlugins in which term also declares a service.
var servicePlugins = strings.Replace(sessionPlugins, `"sessions": true}`, `"sessions": true, "service": {"page": "ui/service.html"}}`, 1)

// The service of a plugin restarts with the window as a restored tab does: at the start the session that the service of the plugin in
// this window owns is adopted, the session of the service of another window is left to the retain of the host, and the retain that
// follows the adoption does not end it (docs/spec/persistent-services.md#owned-sessions).
// contract: service.keeps-its-sessions
func TestTheStartAdoptsTheSessionsOfTheServiceOfTheWindow(t *testing.T) {
	if servicePlugins == sessionPlugins {
		t.Fatal("the plugin term declares no service")
	}
	entry := func(session, surface string) map[string]any {
		return map[string]any{"session": session, "deferred": false, "started": true, "surface": surface, "root": "/work", "creation": "c-" + session,
			"size": map[string]any{"width": 640, "height": 384, "scale": 2}, "plugin": "term", "program": nil, "params": nil}
	}
	owned := &ownedHost{sessions: []map[string]any{
		entry("s-service", "service/"+windowName+"/term"),
		entry("s-elsewhere", "service/project-window-2/term"),
		entry("s-gone", "tab-gone"),
	}}
	calls := owned.table()
	// The service of the window restarts when the window shows the project of its start.
	calls["viewReload"] = func(context.Context, json.RawMessage) (any, error) { return nil, nil }
	f := newTabShell(t, &storedHost{installed: servicePlugins, extra: calls,
		projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term")))}})
	f.open(t)
	f.settle()
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"service/`+windowName+`/term","params":null,"plugin":"term","program":null,"session":"s-service","shownBy":null}]`)
	sent := owned.sent()
	if len(sent) != 1 || sent[0].surface != "tab-gone" || sent[0].body["session"] != "s-gone" {
		t.Fatalf("the start sent %+v, want the end of s-gone alone", sent)
	}
}

// A tab in the box of a group card is a tab of the layout, as the cards of a room are: the start adopts the session that it owns and
// ends nothing, so a reload or a restart keeps the sessions of the members of a room (F2003, docs/spec/persistent-services.md#owned-sessions).
// contract: service.keeps-its-sessions
func TestTheStartAdoptsTheSessionOfATabInsideAGroupCard(t *testing.T) {
	owned := &ownedHost{sessions: []map[string]any{{"session": "s-room", "deferred": false, "started": true, "surface": "tab-owner", "root": "/a",
		"creation": "c-room", "size": map[string]any{"width": 640, "height": 384, "scale": 2}, "plugin": "term", "program": nil, "params": nil}}}
	root := cutNode("x",
		kidNode(0.75, boxNode("card-2", "Room", "main", cutNode("x",
			kidNode(0.5, cardNode("main", tab("tab-owner", "term"))),
			kidNode(0.5, cardNode("card-3", tab("tab-member", "term")))))),
		kidNode(0.25, cardNode("card-4", tab("tab-side", "term"))))
	f := newTabShell(t, &storedHost{installed: sessionPlugins, extra: owned.table(),
		projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa", root))}})
	f.open(t)
	f.settle()
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"tab-owner","params":null,"plugin":"term","program":null,"session":"s-room","shownBy":null}]`)
	if sent := owned.sent(); len(sent) != 0 {
		t.Fatalf("the start sent %+v, want nothing", sent)
	}
}

// An overlay that a tab stores is a surface of its tab: the start adopts the session that the overlay owns, and ends with owner-absent
// the session of an overlay that the tab does not store (F1798-455, docs/spec/persistent-services.md#owned-sessions).
// contract: tab-overlay.keeps-its-sessions
func TestTheStartAdoptsTheSessionOfAnOverlayThatItsTabStores(t *testing.T) {
	entry := func(session, surface string) map[string]any {
		return map[string]any{"session": session, "deferred": false, "started": true, "surface": surface, "root": "/a",
			"creation": "c-" + session, "size": map[string]any{"width": 640, "height": 384, "scale": 2}, "plugin": "term", "program": nil, "params": nil}
	}
	owned := &ownedHost{sessions: []map[string]any{entry("s-overlay", "overlay/tab-owner/term.gui"), entry("s-other", "overlay/tab-owner/term.other")}}
	owner := tab("tab-owner", "term")
	owner["overlays"] = []string{"term.gui"}
	f := newTabShell(t, &storedHost{installed: sessionPlugins, extra: owned.table(),
		projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa", cardNode("main", owner)))}})
	f.open(t)
	f.settle()
	equal(t, f.status("core.sessions"), `[{"input":{"steer":"\r"},"owner":"overlay/tab-owner/term.gui","params":null,"plugin":"term","program":null,"session":"s-overlay","shownBy":null}]`)
	sent := owned.sent()
	if len(sent) != 1 || sent[0].surface != "overlay/tab-owner/term.other" || sent[0].body["operation"] != "end" || sent[0].body["session"] != "s-other" {
		t.Fatalf("the start sent %+v, want the end of s-other alone", sent)
	}
}

// followPlugins holds the plugin follow, whose tabs take the tab that they follow in their params.
const followPlugins = `{"plugins": [
	{"id": "follow", "package": "@scope/plugin-follow", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "follow", "name": "Follow", "description": "follow", "mark": "f", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/index.html"}, "params": {"type": "object", "properties": {"tab": {"type": "string"}}}}}}
]}`

// The kind of a surface comes from what the window holds, not from the form of its id: the view of a tab whose id holds a "/" replaces
// the params of its tab as any tab does (docs/spec/plugins.md#pluginjson).
// contract: tab-params.replaces-the-params-of-the-tab
func TestATabWhoseIdHoldsASlashReplacesItsParams(t *testing.T) {
	var mu sync.Mutex
	var replies []map[string]any
	calls := map[string]workbench.HostCall{"viewReply": func(_ context.Context, argument json.RawMessage) (any, error) {
		var reply map[string]any
		if err := json.Unmarshal(argument, &reply); err != nil {
			return nil, err
		}
		mu.Lock()
		replies = append(replies, reply)
		mu.Unlock()
		return nil, nil
	}}
	stored := &storedHost{installed: followPlugins, extra: calls,
		projects: []map[string]any{gridProject(oneCard(tab("tab/follow", "follow")))}}
	f := newTabShell(t, stored)
	f.open(t)
	f.shell.Event("view-call", []any{map[string]any{"surface": "tab/follow", "plugin": "follow", "generation": 1, "id": 5, "command": "tab.params",
		"params": map[string]any{"params": map[string]any{"tab": "tab-bbbbb1"}}}})
	f.settle()
	mu.Lock()
	defer mu.Unlock()
	if len(replies) == 0 {
		t.Fatal("the view call tab.params has no reply")
	}
	if reply := replies[len(replies)-1]; reply["error"] != nil {
		t.Fatalf("tab.params of the tab tab/follow failed: %v", reply["error"])
	}
	if layout := f.storedLayout(); !strings.Contains(mustJSON(t, layout), `"params":{"tab":"tab-bbbbb1"}`) {
		t.Fatalf("the stored layout holds %s, want the replaced params", mustJSON(t, layout))
	}
}

// A tab is a tab whatever its id holds: core.surfaces reports it with kind tab and its view replaces the params of its tab
// (docs/spec/exposure.md#surface-ids).
// contract: exposure.surface-id-is-opaque
func TestATabIsATabWhateverItsIDHolds(t *testing.T) {
	for _, id := range []string{"tab/follow", "spc-aaaaaa/left/follow.tree", "service/" + windowName + "/follow", "overlay/tab-x/follow.lens",
		"dialog/" + windowName + "/follow/ask"} {
		t.Run(strings.ReplaceAll(id, "/", "_"), func(t *testing.T) {
			var mu sync.Mutex
			var replies []map[string]any
			calls := map[string]workbench.HostCall{"viewReply": func(_ context.Context, argument json.RawMessage) (any, error) {
				var reply map[string]any
				if err := json.Unmarshal(argument, &reply); err != nil {
					return nil, err
				}
				mu.Lock()
				replies = append(replies, reply)
				mu.Unlock()
				return nil, nil
			}}
			f := newTabShell(t, &storedHost{installed: followPlugins, extra: calls,
				projects: []map[string]any{gridProject(oneCard(tab(id, "follow")))}})
			f.open(t)
			var rows []map[string]any
			if err := json.Unmarshal([]byte(f.status("core.surfaces")), &rows); err != nil {
				t.Fatal(err)
			}
			var kind any
			for _, row := range rows {
				if row["surface"] == id {
					kind = row["kind"]
				}
			}
			if kind != "tab" {
				t.Fatalf("core.surfaces reports the tab %s with kind %v in %v, want tab", id, kind, rows)
			}
			f.shell.Event("view-call", []any{map[string]any{"surface": id, "plugin": "follow", "generation": 1, "id": 5, "command": "tab.params",
				"params": map[string]any{"params": map[string]any{"tab": "tab-bbbbb1"}}}})
			f.settle()
			mu.Lock()
			defer mu.Unlock()
			if len(replies) == 0 {
				t.Fatal("the view call tab.params has no reply")
			}
			if reply := replies[len(replies)-1]; reply["error"] != nil {
				t.Fatalf("tab.params of the tab %s failed: %v", id, reply["error"])
			}
		})
	}
}

// The view call tab.params replaces the params of the tab of the view: core.grid and the stored layout hold them, core.layout.open matches
// them, and the refusals are those of the open of a tab (docs/spec/plugins.md#pluginjson).
// contract: tab-params.replaces-the-params-of-the-tab
func TestTheViewOfATabReplacesTheParamsOfItsTab(t *testing.T) {
	var mu sync.Mutex
	var replies []map[string]any
	calls := map[string]workbench.HostCall{"viewReply": func(_ context.Context, argument json.RawMessage) (any, error) {
		var reply map[string]any
		if err := json.Unmarshal(argument, &reply); err != nil {
			return nil, err
		}
		mu.Lock()
		replies = append(replies, reply)
		mu.Unlock()
		return nil, nil
	}}
	stored := &storedHost{installed: followPlugins, extra: calls,
		projects: []map[string]any{gridProject(oneCard(tab("tab-follow", "follow")))}}
	f := newTabShell(t, stored)
	f.open(t)
	call := func(surface string, params any) map[string]any {
		t.Helper()
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "follow", "generation": 1, "id": 5, "command": "tab.params", "params": params}})
		f.settle()
		mu.Lock()
		defer mu.Unlock()
		if len(replies) == 0 {
			t.Fatal("the view call tab.params has no reply")
		}
		return replies[len(replies)-1]
	}
	refused := func(surface string, params any, text string) {
		t.Helper()
		reply := call(surface, params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != text {
			t.Fatalf("tab.params %v of %s answered %v, want the refusal %q", params, surface, reply, text)
		}
	}
	if reply := call("tab-follow", map[string]any{"params": map[string]any{"tab": "tab-bbbbb1"}}); reply["error"] != nil {
		t.Fatalf("tab.params failed: %v", reply["error"])
	}
	if grid := f.status("core.grid"); !strings.Contains(grid, `"params":{"tab":"tab-bbbbb1"}`) {
		t.Fatalf("core.grid holds %s, want the replaced params", grid)
	}
	if layout := f.storedLayout(); !strings.Contains(mustJSON(t, layout), `"params":{"tab":"tab-bbbbb1"}`) {
		t.Fatalf("the stored layout holds %s, want the replaced params", mustJSON(t, layout))
	}
	if _, err := f.plan("core.layout.open", `{"card":"main","plugin":"follow","params":{"tab":"tab-bbbbb1"}}`); err != nil {
		t.Fatal(err)
	}
	if grid := f.status("core.grid"); strings.Count(grid, `"plugin":"follow"`) != 1 {
		t.Fatalf("the open of the replaced params added a tab: %s", grid)
	}
	refused("tab-follow", map[string]any{"params": map[string]any{"tab": 5}}, "params do not match follow surface.params")
	refused("tab-follow", map[string]any{"params": map[string]any{"other": "x"}}, "params do not match follow surface.params: unknown parameter other")
	refused("tab-follow", map[string]any{"tab": "x"}, "view call tab.params takes only params")
	if reply := call("tab-follow", map[string]any{"params": nil}); reply["error"] != nil {
		t.Fatalf("tab.params null failed: %v", reply["error"])
	}
	if grid := f.status("core.grid"); strings.Contains(grid, "tab-bbbbb1") {
		t.Fatalf("core.grid holds %s, want the params removed", grid)
	}
}
