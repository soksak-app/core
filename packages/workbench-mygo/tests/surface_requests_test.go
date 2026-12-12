// The requests for the names that surfaces register: the declarations of the plugins, the surfaces that registered each name, the
// choice of a surface, the forwards to it and the values of its watched statuses, as docs/spec/exposure.md gives them to the main page.
package workbench_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"runtime"
	"strings"
	"testing"
	"time"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// terminalExposes are the declarations of a plugin with a status, two commands and an element.
func terminalExposes() workbench.Exposes {
	return workbench.Exposes{
		Status:   []json.RawMessage{json.RawMessage(`{"name": "textprobe.screen"}`)},
		Commands: []json.RawMessage{json.RawMessage(`{"name": "textprobe.input"}`), json.RawMessage(`{"name": "textprobe.close"}`)},
		Element:  []json.RawMessage{json.RawMessage(`{"name": "textprobe.view"}`)},
	}
}

// surfaceRequests is a window whose host answers each forward with reply, and which holds the tabs of plugins.
type surfaceRequests struct {
	*relay
	registry  *workbench.Registry
	forwards  []map[string]any
	reply     func(request map[string]any) (any, error)
	plugins   map[string]string
	kinds     map[string]string
	preferred []string
	frames    map[string][2]float64
	unloaded  map[string]bool
	behind    bool
	links     workbench.SurfaceLinks
}

func newSurfaceRequests(t *testing.T) *surfaceRequests {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	f := &surfaceRequests{registry: workbench.NewRegistry(declared), plugins: map[string]string{"tab-a": "textprobe", "tab-b": "textprobe", "tab-c": "boxprobe",
		"space/left/fieldprobe": "textprobe"}, kinds: map[string]string{"space/left/fieldprobe": "section"}, frames: map[string][2]float64{}, unloaded: map[string]bool{}}
	f.relay = newRelay(t, f.registry)
	f.reply = func(map[string]any) (any, error) { return map[string]any{"result": "done"}, nil }
	if err := f.registry.Declare("textprobe", terminalExposes()); err != nil {
		t.Fatal(err)
	}
	f.links = workbench.SurfaceLinks{
		Plugin:       func(surface string) string { return f.plugins[surface] },
		Kind:         f.kind,
		Preferred:    func() []string { return f.preferred },
		Unloaded:     func(surface string) bool { return f.unloaded[surface] },
		BehindDialog: func(string) bool { return f.behind },
		Frame: func(surface string) (float64, float64, bool) {
			frame, ok := f.frames[surface]
			return frame[0], frame[1], ok
		},
		Forward: func(request map[string]any, answer func(value any, err error)) {
			encoded, err := json.Marshal(request)
			if err != nil {
				t.Fatal(err)
			}
			var read map[string]any
			if err := json.Unmarshal(encoded, &read); err != nil {
				t.Fatal(err)
			}
			f.forwards = append(f.forwards, read)
			answer(f.reply(read))
		},
		Changed: func(name string, surface *string, value any) {
			change := map[string]any{"name": name, "value": value}
			if surface != nil {
				change["surface"] = *surface
			}
			encoded, err := json.Marshal(change)
			if err != nil {
				t.Fatal(err)
			}
			f.changes <- string(encoded)
		},
		Failed: func(err error) { t.Error(err) },
	}
	f.registry.Link(f.links)
	return f
}

// kind is the kind of a surface: a surface that the window holds is a tab unless kinds names another kind.
func (f *surfaceRequests) kind(surface string) string {
	if kind, named := f.kinds[surface]; named {
		return kind
	}
	if f.plugins[surface] != "" {
		return "tab"
	}
	return ""
}

func (f *surfaceRequests) register(surface, kind, name string) {
	f.t.Helper()
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: surface, Kind: kind, Name: name}); err != nil {
		f.t.Fatal(err)
	}
}

func (f *surfaceRequests) refuses(params string, code int, message string) {
	f.t.Helper()
	got, text := f.refused(f.ask("command.run", params))
	if got != code || text != message {
		f.t.Fatalf("the refusal is %d %q, want %d %q", got, text, code, message)
	}
}

func TestAPluginDeclaresItsOwnNamesOnce(t *testing.T) {
	f := newSurfaceRequests(t)
	foreign := workbench.Exposes{Commands: []json.RawMessage{json.RawMessage(`{"name": "boxprobe.go"}`)}}
	if err := f.registry.Declare("textprobe", foreign); err == nil || err.Error() != "command boxprobe.go does not belong to textprobe" {
		t.Fatalf("the foreign name gave %v", err)
	}
	if err := f.registry.Declare("textprobe", terminalExposes()); err == nil || err.Error() != "status textprobe.screen is declared twice" {
		t.Fatalf("the second declaration gave %v", err)
	}
	if err := f.registry.Declare("textprobe", workbench.Exposes{Status: []json.RawMessage{json.RawMessage(`{}`)}}); err == nil {
		t.Fatal("an entry without a name was declared")
	}
}

func TestTheListHoldsThePluginNamesWithTheirRegistration(t *testing.T) {
	f := newSurfaceRequests(t)
	registered := func(key, name string) bool {
		t.Helper()
		list, _ := f.ask("exposure.list", `{}`)["result"].(map[string]any)
		for _, entry := range list[key].([]any) {
			row := entry.(map[string]any)
			if row["name"] == name {
				return row["registered"].(bool)
			}
		}
		t.Fatalf("the list has no %s %s", key, name)
		return false
	}
	if registered("commands", "textprobe.input") || registered("status", "textprobe.screen") || registered("element", "textprobe.view") {
		t.Fatal("a name that no surface registered is registered")
	}
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-a", "status", "textprobe.screen")
	f.register("tab-a", "element", "textprobe.view")
	if !registered("commands", "textprobe.input") || !registered("status", "textprobe.screen") || !registered("element", "textprobe.view") {
		t.Fatal("a registered name is not registered")
	}
	f.register("tab-a", "status", "core.surface.input")
	if !registered("status", "core.surface.input") {
		t.Fatal("a core name of a surface is not registered")
	}
}

func TestARegistrationThatTheDeclarationRefusesIsAnError(t *testing.T) {
	f := newSurfaceRequests(t)
	cases := []struct {
		event workbench.SurfaceRegistered
		text  string
	}{
		{workbench.SurfaceRegistered{Surface: "tab-a", Kind: "command", Name: "textprobe.none"}, "surface tab-a registered undeclared command textprobe.none"},
		{workbench.SurfaceRegistered{Surface: "tab-a", Kind: "command", Name: "core.card.split"}, "surface tab-a registered undeclared command core.card.split"},
		{workbench.SurfaceRegistered{Surface: "tab-c", Kind: "command", Name: "textprobe.input"}, "surface tab-c of plugin boxprobe cannot register textprobe.input"},
	}
	for _, each := range cases {
		if err := f.registry.Registered(each.event); err == nil || err.Error() != each.text {
			t.Fatalf("%v gave %v", each.event, err)
		}
	}
	// The registration of a surface that the window closed meanwhile names no surface, and its end follows.
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-gone", Kind: "command", Name: "textprobe.input"}); err != nil {
		t.Fatal(err)
	}
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`, workbench.Unregistered, "command textprobe.input is not registered")
}

// A tab is a tab whatever its id holds: a request without a surface for a name that the view of the tab alone registered goes to
// it, and a tab whose id has the form of a service id is no service that answers before the preferred tab
// (docs/spec/exposure.md#surface-ids).
// contract: exposure.surface-id-is-opaque
func TestARequestWithoutASurfaceTellsATabByWhatTheWindowHolds(t *testing.T) {
	input := `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`
	for _, id := range []string{"tab/a", "spc-aaaaaa/left/textprobe.tree", "overlay/tab-a/textprobe.lens", "dialog/main/textprobe/ask",
		"service/main/textprobe"} {
		f := newSurfaceRequests(t)
		f.plugins[id] = "textprobe"
		f.register(id, "command", "textprobe.input")
		if reply := f.ask("command.run", input); reply["result"] != "done" {
			t.Fatalf("the request without a surface for the command of the tab %s answered %v", id, reply)
		}
		if got := f.last()["surface"]; got != id {
			t.Fatalf("the request without a surface went to %v, want the tab %s", got, id)
		}
	}
	f := newSurfaceRequests(t)
	f.plugins["service/main/textprobe"] = "textprobe"
	f.register("service/main/textprobe", "command", "textprobe.input")
	f.register("tab-a", "command", "textprobe.input")
	f.preferred = []string{"tab-a"}
	if reply := f.ask("command.run", input); reply["result"] != "done" {
		t.Fatalf("the reply is %v", reply)
	}
	if got := f.last()["surface"]; got != "tab-a" {
		t.Fatalf("the request without a surface went to %v, want the preferred tab tab-a before the tab service/main/textprobe", got)
	}
}

func TestARequestChoosesTheSurfaceOfItsName(t *testing.T) {
	f := newSurfaceRequests(t)
	input := `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {"data": "x"}}`
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.none", "params": {}}`, workbench.UnknownName, "unknown command textprobe.none")
	f.refuses(input, workbench.Unregistered, "command textprobe.input is not registered")
	f.register("space/left/fieldprobe", "command", "textprobe.input")
	f.refuses(input, workbench.Unregistered, "command textprobe.input is not registered")
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-b", "command", "textprobe.input")
	chosen := func() any {
		t.Helper()
		reply := f.ask("command.run", input)
		if reply["result"] != "done" {
			t.Fatalf("the reply is %v", reply)
		}
		return f.forwards[len(f.forwards)-1]["surface"]
	}
	if got := chosen(); got != "tab-b" {
		t.Fatalf("the last registration was not chosen: %v", got)
	}
	f.preferred = []string{"tab-c", "tab-a"}
	if got := chosen(); got != "tab-a" {
		t.Fatalf("the first preferred surface that registered was not chosen: %v", got)
	}
	f.preferred = nil
	f.register("tab-a", "command", "textprobe.input")
	if got := chosen(); got != "tab-a" {
		t.Fatalf("a repeated registration did not move the surface last: %v", got)
	}
	named := `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": "tab-b"}`
	f.ask("command.run", named)
	last := f.forwards[len(f.forwards)-1]
	if last["surface"] != "tab-b" || last["method"] != "command.run" {
		t.Fatalf("the forward is %v", last)
	}
	if !reflect.DeepEqual(last["params"], map[string]any{"caller": map[string]any{"kind": "outside"}, "name": "textprobe.input", "params": map[string]any{}, "surface": "tab-b"}) {
		t.Fatalf("the forward changed the params: %v", last["params"])
	}
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": "tab-c"}`, workbench.Unregistered, "surface tab-c has not registered command textprobe.input")
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": 7}`, workbench.InvalidParams, "surface must be a string")
	f.unloaded["tab-c"] = true
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": "tab-c"}`, workbench.Unregistered, "tab tab-c is unloaded")
	f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": "space/left/fieldprobe"}`)
	if got := f.forwards[len(f.forwards)-1]["surface"]; got != "space/left/fieldprobe" {
		t.Fatalf("a section that a request names was not chosen: %v", got)
	}
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-a", Closed: true}); err != nil {
		t.Fatal(err)
	}
	if got := chosen(); got != "tab-b" {
		t.Fatalf("a closed surface was chosen: %v", got)
	}
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-b", Closed: true}); err != nil {
		t.Fatal(err)
	}
	f.refuses(input, workbench.Unregistered, "command textprobe.input is not registered")
}

// A forward carries no time limit: it ends by the reply of the surface.
func TestAForwardCarriesNoTimeoutAndTheReplyOfTheSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-a", "command", "textprobe.close")
	f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.close", "params": {}}`)
	for _, forward := range f.forwards {
		if _, present := forward["timeout"]; present {
			t.Fatalf("a forward carries a time limit: %v", forward)
		}
	}
	if f.forwards[0]["id"] == f.forwards[1]["id"] {
		t.Fatal("two forwards have one id")
	}
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	if reply := f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`); reply["result"] != nil {
		t.Fatalf("a reply without a result answered %v", reply)
	}
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"error": map[string]any{"code": 1005, "message": "no reply"}}, nil
	}
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`, 1005, "no reply")
	f.reply = func(map[string]any) (any, error) { return nil, errors.New("no window") }
	f.refuses(`{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`, workbench.Failed, "no window")
}

func TestAForwardedCommandIsRecordedWhenItEnds(t *testing.T) {
	f := newSurfaceRequests(t)
	var names []string
	var failures []error
	f.registry.Record(func(name string, _ time.Duration, failure error) {
		names = append(names, name)
		failures = append(failures, failure)
	})
	f.register("tab-a", "command", "textprobe.input")
	f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"error": map[string]any{"code": 1002, "message": "gone"}}, nil
	}
	f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}}`)
	if strings.Join(names, " ") != "textprobe.input textprobe.input" || failures[0] != nil || failures[1] == nil {
		t.Fatalf("recorded %v with %v", names, failures)
	}
}

func TestTheStatusAndTheElementOfASurfaceAreForwarded(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "status", "textprobe.screen")
	f.register("tab-a", "element", "textprobe.view")
	f.reply = func(map[string]any) (any, error) { return map[string]any{"result": map[string]any{"rows": 2}}, nil }
	if got := f.ask("status.get", `{"name": "textprobe.screen"}`)["result"]; !reflect.DeepEqual(got, map[string]any{"rows": float64(2)}) {
		t.Fatalf("the status is %v", got)
	}
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"result": map[string]any{"x": 3, "y": 4, "width": 10, "height": 20, "zoom": 1}}, nil
	}
	f.refuses2("element.rect", `{"name": "textprobe.view"}`, workbench.Failed, "surface tab-a has no valid applied frame")
	f.frames["tab-a"] = [2]float64{100, 50}
	want := map[string]any{"x": float64(103), "y": float64(54), "width": float64(10), "height": float64(20), "zoom": float64(1),
		"document": map[string]any{"x": float64(0), "y": float64(0)}}
	if got := f.ask("element.rect", `{"name": "textprobe.view"}`)["result"]; !reflect.DeepEqual(got, want) {
		t.Fatalf("the rectangle is %v", got)
	}
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	if reply := f.ask("element.act", `{"name": "textprobe.view", "action": "click"}`); reply["result"] != nil {
		t.Fatalf("the action answered %v", reply)
	}
	if last := f.forwards[len(f.forwards)-1]; last["method"] != "element.act" {
		t.Fatalf("the forward is %v", last)
	}
}

// An open dialog stands over a surface: the rectangle stays and an action does not reach the surface (docs/spec/exposure.md).
func TestAnOpenDialogRefusesAnActionOnASurfaceElementAndKeepsItsPlace(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "element", "textprobe.view")
	f.frames["tab-a"] = [2]float64{100, 50}
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"result": map[string]any{"x": 3, "y": 4, "width": 10, "height": 20, "zoom": 1}}, nil
	}
	f.behind = true
	if got := f.ask("element.rect", `{"name": "textprobe.view"}`)["result"].(map[string]any); got["x"] != float64(103) || got["y"] != float64(54) {
		t.Fatalf("the rectangle is %v", got)
	}
	forwards := len(f.forwards)
	f.refuses2("element.act", `{"name": "textprobe.view", "action": "click"}`, 1010, "element textprobe.view is behind the open dialog and takes no action")
	if len(f.forwards) != forwards {
		t.Fatalf("the action reached the surface: %v", f.forwards[len(f.forwards)-1])
	}
	f.behind = false
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	if reply := f.ask("element.act", `{"name": "textprobe.view", "action": "click"}`); reply["error"] != nil {
		t.Fatalf("after the dialog the action answered %v", reply)
	}
}

func (f *surfaceRequests) refuses2(method, params string, code int, message string) {
	f.t.Helper()
	got, text := f.refused(f.ask(method, params))
	if got != code || text != message {
		f.t.Fatalf("the refusal is %d %q, want %d %q", got, text, code, message)
	}
}

func (f *surfaceRequests) deliver(surface, name, value string, version int64) {
	f.t.Helper()
	f.registry.Deliver(workbench.SurfaceChange{Surface: surface, Name: name, Value: json.RawMessage(value), Version: version})
}

func TestAWatchOfASurfaceFollowsItsVersions(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "status", "textprobe.screen")
	f.reply = func(request map[string]any) (any, error) {
		// The surface sends the current value as it starts the watch, before its reply.
		if request["method"] == "status.watch" {
			f.deliver("tab-a", "textprobe.screen", `"first"`, 1)
		}
		return map[string]any{}, nil
	}
	if reply := f.ask("status.watch", `{"name": "textprobe.screen"}`); reply["result"] != nil {
		t.Fatalf("the watch answered %v", reply)
	}
	if !reflect.DeepEqual(f.forwards[0]["params"], map[string]any{"name": "textprobe.screen"}) {
		t.Fatalf("the watch forwarded %v", f.forwards[0])
	}
	if got := <-f.changes; got != `{"name":"textprobe.screen","value":"first"}` {
		t.Fatalf("the change is %s", got)
	}
	f.deliver("tab-a", "textprobe.screen", `"old"`, 1)
	f.deliver("tab-b", "textprobe.screen", `"other"`, 9)
	f.deliver("tab-a", "textprobe.screen", `"second"`, 2)
	if got := <-f.changes; got != `{"name":"textprobe.screen","value":"second"}` {
		t.Fatalf("the change is %s", got)
	}
	f.ask("status.watch", `{"name": "textprobe.screen"}`)
	if len(f.forwards) != 1 {
		t.Fatalf("a repeated watch forwarded %v", f.forwards)
	}
	// A second watch of a name that the surface follows receives from version 0, so it receives the current value again.
	f.ask("status.watch", `{"name": "textprobe.screen", "surface": "tab-a"}`)
	if got := <-f.changes; got != `{"name":"textprobe.screen","surface":"tab-a","value":"first"}` {
		t.Fatalf("the change is %s", got)
	}
	f.deliver("tab-a", "textprobe.screen", `"third"`, 3)
	seen := map[string]bool{<-f.changes: true, <-f.changes: true}
	if !seen[`{"name":"textprobe.screen","value":"third"}`] || !seen[`{"name":"textprobe.screen","surface":"tab-a","value":"third"}`] {
		t.Fatalf("the changes are %v", seen)
	}
	f.ask("status.unwatch", `{"name": "textprobe.screen"}`)
	if last := f.forwards[len(f.forwards)-1]; last["method"] == "status.unwatch" {
		t.Fatal("an unwatch ended the watch that another request shares")
	}
	f.ask("status.unwatch", `{"name": "textprobe.screen", "surface": "tab-a"}`)
	if last := f.forwards[len(f.forwards)-1]; last["method"] != "status.unwatch" || !reflect.DeepEqual(last["params"], map[string]any{"name": "textprobe.screen"}) {
		t.Fatalf("the forward is %v", last)
	}
	count := len(f.forwards)
	f.ask("status.unwatch", `{"name": "textprobe.screen"}`)
	if len(f.forwards) != count {
		t.Fatalf("an unwatch of no watch forwarded %v", f.forwards[count:])
	}
	f.deliver("tab-a", "textprobe.screen", `"late"`, 4)
	select {
	case got := <-f.changes:
		t.Fatalf("a value after the end of the watch reached the host: %s", got)
	default:
	}
}

func TestAWatchThatTheSurfaceRefusesEnds(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "status", "textprobe.screen")
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"error": map[string]any{"code": 1002, "message": "no value"}}, nil
	}
	f.refuses2("status.watch", `{"name": "textprobe.screen"}`, 1002, "no value")
	f.ask("status.watch", `{"name": "textprobe.screen"}`)
	if len(f.forwards) != 2 {
		t.Fatalf("the refused watch stayed: %v", f.forwards)
	}
}

func TestAClosedSurfaceEndsItsWatches(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "status", "textprobe.screen")
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	f.ask("status.watch", `{"name": "textprobe.screen"}`)
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-a", Closed: true}); err != nil {
		t.Fatal(err)
	}
	f.deliver("tab-a", "textprobe.screen", `"late"`, 1)
	select {
	case got := <-f.changes:
		t.Fatalf("a closed surface reached the host: %s", got)
	default:
	}
	f.register("tab-a", "status", "textprobe.screen")
	f.ask("status.watch", `{"name": "textprobe.screen"}`)
	if len(f.forwards) != 2 {
		t.Fatalf("the watch of the closed surface stayed: %v", f.forwards)
	}
}

// last returns the last forward.
func (f *surfaceRequests) last() map[string]any {
	f.t.Helper()
	if len(f.forwards) == 0 {
		f.t.Fatal("no forward")
	}
	return f.forwards[len(f.forwards)-1]
}

func TestAControlOfASurfaceRunsItsCommandOnThatSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-b", "command", "textprobe.input")
	var result any
	var failure error
	f.registry.RunOn("textprobe.input", nil, "tab-a", func(value any, err error) { result, failure = value, err })
	if failure != nil || string(result.(json.RawMessage)) != `"done"` {
		t.Fatalf("the run answered %v %v", result, failure)
	}
	if got := f.last(); got["surface"] != "tab-a" || !reflect.DeepEqual(got["params"], map[string]any{"name": "textprobe.input", "params": map[string]any{}, "surface": "tab-a", "caller": map[string]any{"kind": "core"}}) {
		t.Fatalf("the forward is %v", got)
	}
	f.registry.RunOn("textprobe.input", nil, "tab-c", func(_ any, err error) { failure = err })
	if failure == nil || failure.Error() != "surface tab-c has not registered command textprobe.input" {
		t.Fatalf("the run gave %v", failure)
	}
}

// A request command.run without a valid caller is refused before it reaches a surface or a command, as the registry of the page refuses
// it (docs/spec/exposure.md#the-caller-of-a-command).
func TestACommandRequestWithoutACallerIsRefused(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "command", "textprobe.input")
	before := len(f.forwards)
	for _, caller := range []string{``, `,"caller":null`, `,"caller":{"kind":"surface"}`, `,"caller":{"kind":"core","surface":"tab-a"}`} {
		request := json.RawMessage(`{"name":"textprobe.input","params":{},"surface":"tab-a"` + caller + `}`)
		var failure error
		f.registry.Reply("command.run", request, nil, func(_ any, err error) { failure = err })
		if failure == nil || failure.Error() != "command.run for textprobe.input requires a caller" {
			t.Fatalf("the reply to %s gave %v", request, failure)
		}
		if _, err := f.registry.Answer("command.run", request, nil); err == nil || err.Error() != "command.run for textprobe.input requires a caller" {
			t.Fatalf("the answer to %s gave %v", request, err)
		}
	}
	if len(f.forwards) != before {
		t.Fatalf("a request without a caller was forwarded: %v", f.forwards[before:])
	}
}

func TestAViewRunsTheCommandsOfItsPlugin(t *testing.T) {
	f := newSurfaceRequests(t)
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-b", "command", "textprobe.input")
	f.register("space/left/fieldprobe", "command", "textprobe.input")
	run := func(surface, caller string) (any, error) {
		t.Helper()
		var surfaceOf any
		var failure error
		f.registry.RunOwned("textprobe.input", json.RawMessage(`{"data": "x"}`), json.RawMessage(`["cid"]`), "textprobe", surface, caller, json.RawMessage(`{"kind":"surface","surface":"tab-v"}`), func(_ any, err error) {
			failure = err
			if err == nil {
				surfaceOf = f.last()["surface"]
			}
		})
		return surfaceOf, failure
	}
	if got, err := run("tab-a", "tab-b"); err != nil || got != "tab-a" {
		t.Fatalf("a named surface gave %v %v", got, err)
	}
	if params := f.last()["params"].(map[string]any); !reflect.DeepEqual(params["cids"], []any{"cid"}) {
		t.Fatalf("the cause did not follow: %v", params)
	}
	// The caller of the command is the view that made the call, whichever surface answers it (docs/spec/exposure.md#the-caller-of-a-command).
	if params := f.last()["params"].(map[string]any); !reflect.DeepEqual(params["caller"], map[string]any{"kind": "surface", "surface": "tab-v"}) {
		t.Fatalf("the caller did not follow: %v", params)
	}
	if got, err := run("", "space/left/fieldprobe"); err != nil || got != "space/left/fieldprobe" {
		t.Fatalf("a section that runs its own command gave %v %v", got, err)
	}
	if got, err := run("", "tab-c"); err != nil || got != "tab-b" {
		t.Fatalf("a caller that did not register gave %v %v", got, err)
	}
	f.preferred = []string{"tab-a"}
	if got, err := run("", ""); err != nil || got != "tab-a" {
		t.Fatalf("the preferred surface gave %v %v", got, err)
	}
	if _, err := run("tab-c", ""); err == nil || err.Error() != "surface tab-c has not registered command textprobe.input" {
		t.Fatalf("a surface of another plugin gave %v", err)
	}
	f.plugins = map[string]string{"tab-a": "boxprobe", "tab-b": "boxprobe"}
	if _, err := run("", ""); err == nil || err.Error() != "owner textprobe has not registered command textprobe.input" {
		t.Fatalf("no surface of the owner gave %v", err)
	}
}

// A view of another plugin runs a command that no tab surface of the owner registered on the section surface of the owner that
// registered it first, hidden or shown, and on a tab surface of the owner once one registers it; a view of the owner itself keeps the
// choice of the tab surfaces (docs/spec/exposure.md#choosing-a-surface).
func TestAViewOfAnotherPluginRunsACommandOnASectionOfTheOwner(t *testing.T) {
	f := newSurfaceRequests(t)
	f.plugins["space/right/listprobe"] = "textprobe"
	f.kinds["space/right/listprobe"] = "section"
	f.register("space/right/listprobe", "command", "textprobe.input")
	f.register("space/left/fieldprobe", "command", "textprobe.input")
	run := func(caller string) (any, error) {
		t.Helper()
		var surfaceOf any
		var failure error
		f.registry.RunOwned("textprobe.input", json.RawMessage(`{}`), json.RawMessage(`[]`), "textprobe", "", caller, json.RawMessage(`{"kind":"surface","surface":"tab-v"}`), func(_ any, err error) {
			failure = err
			if err == nil {
				surfaceOf = f.last()["surface"]
			}
		})
		return surfaceOf, failure
	}
	if got, err := run("tab-c"); err != nil || got != "space/right/listprobe" {
		t.Fatalf("a view of another plugin gave %v %v", got, err)
	}
	if _, err := run("tab-a"); err == nil || err.Error() != "owner textprobe has not registered command textprobe.input" {
		t.Fatalf("a view of the owner that did not register the command gave %v", err)
	}
	f.register("tab-b", "command", "textprobe.input")
	if got, err := run("tab-c"); err != nil || got != "tab-b" {
		t.Fatalf("a view of another plugin with a tab of the owner gave %v %v", got, err)
	}
}

// An observer of a view of another plugin follows the section surface of the owner while no tab surface registered the status, and
// moves to a tab surface of the owner that registers it; an observer without the owner follows no section.
func TestAnObserverOfAnotherPluginFollowsASectionOfTheOwner(t *testing.T) {
	f := newSurfaceRequests(t)
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	f.register("space/left/fieldprobe", "status", "textprobe.screen")
	var plain []any
	stopPlain := f.registry.Observe("textprobe.screen", nil, false, func(value any) { plain = append(plain, value) })
	if len(f.forwards) != 0 || len(plain) != 1 || plain[0] != nil {
		t.Fatalf("an observer without the owner followed a section: %v %v", f.forwards, plain)
	}
	stopPlain()
	stop := f.registry.ObserveOther("textprobe.screen", "textprobe", func(any) {})
	if last := f.last(); last["method"] != "status.watch" || last["surface"] != "space/left/fieldprobe" {
		t.Fatalf("the forward is %v", last)
	}
	f.register("tab-a", "status", "textprobe.screen")
	if n := len(f.forwards); n != 3 || f.forwards[1]["method"] != "status.unwatch" || f.forwards[1]["surface"] != "space/left/fieldprobe" ||
		f.forwards[2]["method"] != "status.watch" || f.forwards[2]["surface"] != "tab-a" {
		t.Fatalf("the watch did not move to the tab: %v", f.forwards)
	}
	stop()
}

func TestAnObserverFollowsTheSurfaceThatHoldsTheStatus(t *testing.T) {
	f := newSurfaceRequests(t)
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	var values []any
	stop := f.registry.Observe("textprobe.screen", nil, false, func(value any) { values = append(values, value) })
	if len(values) != 1 || values[0] != nil {
		t.Fatalf("an observer without a surface received %v", values)
	}
	f.register("tab-a", "status", "textprobe.screen")
	if last := f.last(); last["method"] != "status.watch" || last["surface"] != "tab-a" {
		t.Fatalf("the forward is %v", last)
	}
	f.deliver("tab-a", "textprobe.screen", `"one"`, 1)
	if len(values) != 2 || string(values[1].(json.RawMessage)) != `"one"` {
		t.Fatalf("the observer received %v", values)
	}
	select {
	case got := <-f.changes:
		t.Fatalf("a value that only this window watches reached the host: %s", got)
	default:
	}
	// A request of the host that names the surface shares the watch and stays after an unwatch of nothing else.
	f.ask("status.watch", `{"name": "textprobe.screen", "surface": "tab-a"}`)
	if len(f.forwards) != 1 {
		t.Fatalf("the shared watch forwarded %v", f.forwards)
	}
	f.ask("status.unwatch", `{"name": "textprobe.screen", "surface": "tab-a"}`)
	if len(f.forwards) != 1 {
		t.Fatalf("the unwatch ended the watch of the observer: %v", f.forwards)
	}
	f.register("tab-b", "status", "textprobe.screen")
	if len(f.forwards) != 3 || f.forwards[1]["method"] != "status.unwatch" || f.forwards[1]["surface"] != "tab-a" ||
		f.forwards[2]["method"] != "status.watch" || f.forwards[2]["surface"] != "tab-b" {
		t.Fatalf("the watch did not move: %v", f.forwards)
	}
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-b", Closed: true}); err != nil {
		t.Fatal(err)
	}
	if last := f.last(); last["surface"] != "tab-a" || last["method"] != "status.watch" {
		t.Fatalf("the observer stayed on a closed surface: %v", last)
	}
	stop()
	if last := f.last(); last["surface"] != "tab-a" || last["method"] != "status.unwatch" {
		t.Fatalf("the end of the observer forwarded %v", last)
	}
	count := len(values)
	f.deliver("tab-a", "textprobe.screen", `"late"`, 9)
	if len(values) != count {
		t.Fatalf("an ended observer received %v", values)
	}
}

// A tab that the window closed keeps its registrations until the host ends its view; a registration change in that time chooses
// again, and the choice takes no surface that the window no longer holds (docs/spec/exposure.md#choosing-a-surface).
func TestAnObserverLeavesATabThatTheWindowClosedBeforeItsRegistrationsEnd(t *testing.T) {
	f := newSurfaceRequests(t)
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	f.register("tab-a", "status", "textprobe.screen")
	f.register("tab-b", "status", "textprobe.screen")
	stop := f.registry.Observe("textprobe.screen", nil, false, func(any) {})
	var exact []any
	stopExact, _ := f.registry.ObserveSurface("textprobe.screen", "tab-b", func(value any) { exact = append(exact, value) })
	if last := f.last(); len(f.forwards) != 2 || last["method"] != "status.get" || last["surface"] != "tab-b" {
		t.Fatalf("the observers do not follow the last registration: %v", f.forwards)
	}
	delete(f.plugins, "tab-b")
	f.register("tab-a", "command", "textprobe.input")
	moved := []string{}
	for _, forward := range f.forwards[2:] {
		moved = append(moved, fmt.Sprint(forward["method"], " ", forward["surface"]))
	}
	if want := []string{"status.watch tab-a", "status.unwatch tab-b"}; !reflect.DeepEqual(moved, want) || len(exact) != 2 || exact[1] != nil {
		t.Fatalf("the observers stayed on a tab that the window closed: %v, the exact observer received %v", moved, exact)
	}
	stopExact()
	stop()
}

func TestAnExactObserverFollowsOnlyItsSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	f.reply = func(map[string]any) (any, error) { return map[string]any{}, nil }
	wanted := "tab-b"
	var values []any
	f.register("tab-a", "status", "textprobe.screen")
	f.registry.Observe("textprobe.screen", &wanted, true, func(value any) { values = append(values, value) })
	if len(f.forwards) != 0 || len(values) != 1 || values[0] != nil {
		t.Fatalf("the observer followed another surface: %v %v", f.forwards, values)
	}
	f.register("tab-b", "status", "textprobe.screen")
	if last := f.last(); last["surface"] != "tab-b" {
		t.Fatalf("the forward is %v", last)
	}
}

func TestAFailedObservationIsReported(t *testing.T) {
	f := newSurfaceRequests(t)
	var failures []string
	links := f.links
	links.Failed = func(err error) { failures = append(failures, err.Error()) }
	f.registry.Link(links)
	f.register("tab-a", "status", "textprobe.screen")
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"error": map[string]any{"code": workbench.Gone, "message": "ended"}}, nil
	}
	stop := f.registry.Observe("textprobe.screen", nil, false, func(any) {})
	stop()
	f.reply = func(map[string]any) (any, error) {
		return map[string]any{"error": map[string]any{"code": workbench.Failed, "message": "no value"}}, nil
	}
	f.registry.Observe("textprobe.screen", nil, false, func(any) {})
	if len(failures) != 1 || failures[0] != "textprobe.screen on tab-a: no value" {
		t.Fatalf("the failures are %v", failures)
	}
}

// The window holds what the plugins wrote, so the registry keeps those bytes and decodes them when a listing asks.
func TestTheRegistryHoldsNoCopyOfTheDeclarations(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	exposes := workbench.Exposes{}
	written := 0
	for i := range 1000 {
		raw := json.RawMessage(fmt.Sprintf(`{"name": "textprobe.command-%d", "description": %q, "params": {"type": "object",
			"properties": {"surface": {"type": "string"}, "text": {"type": "string"}}}}`, i, strings.Repeat("word ", 40)))
		exposes.Commands = append(exposes.Commands, raw)
		written += len(raw)
	}
	n := heldBytes(func() any {
		registry := workbench.NewRegistry(declared)
		if err := registry.Declare("textprobe", exposes); err != nil {
			t.Fatal(err)
		}
		return registry
	})
	runtime.KeepAlive(exposes)
	if n > uint64(written) {
		t.Errorf("the registry holds %d kB for %d kB of declarations", n>>10, written>>10)
	}
}

// A command declaration with timeout is refused, and nothing of its declarations is added.
func TestACommandDeclarationWithATimeoutIsRefused(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, timeout := range []string{"1", "10000", "600000", "0", `"100"`} {
		registry := workbench.NewRegistry(declared)
		err := registry.Declare("textprobe", workbench.Exposes{
			Status:   []json.RawMessage{json.RawMessage(`{"name": "textprobe.screen"}`)},
			Commands: []json.RawMessage{json.RawMessage(`{"name": "textprobe.close", "timeout": ` + timeout + `}`)},
		})
		if err == nil || err.Error() != "textprobe exposes textprobe.close: timeout is not a member of a command declaration" {
			t.Fatalf("a declaration with timeout %s gave %v", timeout, err)
		}
		if err := registry.Declare("textprobe", workbench.Exposes{Status: []json.RawMessage{json.RawMessage(`{"name": "textprobe.screen"}`)}}); err != nil {
			t.Fatalf("the refused declaration with timeout %s kept a status: %v", timeout, err)
		}
	}
}

// A forward that serves a request of the host names that request as origin, so the end of the request ends the forward; a forward
// that the workbench starts itself names none (exposureForward in docs/spec/exposure.md#relay).
func TestAForwardNamesTheRequestThatItServes(t *testing.T) {
	f := newSurfaceRequests(t)
	f.frames["tab-a"] = [2]float64{0, 0}
	f.register("tab-a", "command", "textprobe.input")
	f.register("tab-a", "status", "textprobe.screen")
	f.registry.SnapshotPartsOf(func() (workbench.SnapshotParts, error) {
		return workbench.SnapshotParts{Plugins: []workbench.PluginDescription{},
			Surfaces: []workbench.SnapshotSurface{{Surface: "tab-a", Plugin: "textprobe", Kind: "tab", State: "loaded", Visible: true}}}, nil
	})
	f.reply = func(request map[string]any) (any, error) {
		if request["method"] == "exposure.snapshot" {
			return map[string]any{"result": map[string]any{"status": []any{}, "commands": []any{}, "element": []any{}}}, nil
		}
		return map[string]any{"result": nil}, nil
	}
	if reply := f.ask("command.run", `{"caller":{"kind":"outside"},"name": "textprobe.input", "params": {}, "surface": "tab-a"}`); reply["error"] != nil {
		t.Fatalf("the command answered %v", reply)
	}
	if reply := f.ask("exposure.snapshot", `{}`); reply["error"] != nil {
		t.Fatalf("the snapshot answered %v", reply)
	}
	if reply := f.ask("status.watch", `{"name": "textprobe.screen"}`); reply["error"] != nil {
		t.Fatalf("the watch answered %v", reply)
	}
	stop := f.registry.Observe("textprobe.screen", nil, false, func(any) {})
	defer stop()
	var origins []string
	for _, forward := range f.forwards {
		origin, named := forward["origin"]
		origins = append(origins, fmt.Sprintf("%v %v %v", forward["method"], named, origin))
	}
	want := []string{"command.run true 7", "exposure.snapshot true 7", "status.watch true 7", "status.watch false <nil>"}
	if !reflect.DeepEqual(origins, want) {
		t.Fatalf("the forwards are %q, want %q", origins, want)
	}
}

// A status that a service registers with served is held on the spec surface, also when the host announces it again, a watch of the
// spec surface is forwarded to the service with served and takes the values of the service for that surface, and the close of the
// service ends it; served from a surface that is not a service or of another kind is refused.
// contract: service.records-spec-statuses-with-the-service
func TestAStatusThatAServiceRegistersOnASpecSurfaceIsHeldOnThatSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	const service = "service/main/textprobe"
	f.plugins[service] = "textprobe"
	f.kinds[service] = "service"
	registration := workbench.SurfaceRegistered{Surface: service, Kind: "status", Name: "textprobe.screen", Served: "tab-a"}
	for range 2 {
		if err := f.registry.Registered(registration); err != nil {
			t.Fatal(err)
		}
	}
	if entries := f.registry.EntriesOf("tab-a"); !reflect.DeepEqual(entries, []string{"status textprobe.screen"}) {
		t.Fatalf("the spec surface holds %v", entries)
	}
	if entries := f.registry.EntriesOf(service); len(entries) != 0 {
		t.Fatalf("the service holds %v", entries)
	}
	f.reply = func(request map[string]any) (any, error) {
		if request["method"] == "status.watch" {
			f.deliver("tab-a", "textprobe.screen", `"first"`, 1)
		}
		return map[string]any{}, nil
	}
	f.ask("status.watch", `{"name": "textprobe.screen", "surface": "tab-a"}`)
	if got := f.last(); got["surface"] != service || got["served"] != "tab-a" {
		t.Fatalf("the watch of the spec surface was forwarded as %v", got)
	}
	if got := <-f.changes; got != `{"name":"textprobe.screen","surface":"tab-a","value":"first"}` {
		t.Fatalf("the change is %s", got)
	}
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: service, Closed: true}); err != nil {
		t.Fatal(err)
	}
	if entries := f.registry.EntriesOf("tab-a"); len(entries) != 0 {
		t.Fatalf("the spec surface holds %v after the close of the service", entries)
	}
	for _, refused := range []workbench.SurfaceRegistered{
		{Surface: "tab-b", Kind: "status", Name: "textprobe.screen", Served: "tab-a"},
		{Surface: service, Kind: "command", Name: "textprobe.input", Served: "tab-a"},
	} {
		if err := f.registry.Registered(refused); err == nil || err.Error() != "only a service registers a status on a served surface" {
			t.Fatalf("%v gave %v", refused, err)
		}
	}
}

// A window snapshot asks no document of a spec surface whose registrations are only the statuses of its service, because a spec
// surface has no view; its group has no entries (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
// contract: service.records-spec-statuses-with-the-service
func TestASnapshotAsksNoDocumentOfASpecSurfaceWithOnlyServedStatuses(t *testing.T) {
	f := newSurfaceRequests(t)
	const service = "service/main/textprobe"
	f.plugins[service] = "textprobe"
	f.kinds[service] = "service"
	if err := f.registry.Registered(workbench.SurfaceRegistered{Surface: service, Kind: "status", Name: "textprobe.screen", Served: "tab-a"}); err != nil {
		t.Fatal(err)
	}
	f.registry.SnapshotPartsOf(func() (workbench.SnapshotParts, error) {
		return workbench.SnapshotParts{Plugins: []workbench.PluginDescription{},
			Surfaces: []workbench.SnapshotSurface{{Surface: "tab-a", Plugin: "textprobe", Kind: "tab", State: "loaded", Visible: true}}}, nil
	})
	if reply := f.ask("exposure.snapshot", `{}`); reply["error"] != nil {
		t.Fatalf("the snapshot answered %v", reply)
	}
	for _, forward := range f.forwards {
		if forward["method"] == "exposure.snapshot" {
			t.Fatalf("the snapshot was forwarded as %v", forward)
		}
	}
}

// A tab surface does not register a core element of the layer frame itself: core registers it for the view under that surface
// (core.exposure.register, docs/spec/exposure.md#surface-documents).
func TestCoreRegistersTheLayerFrameElementsOfATabSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	err := f.registry.Registered(workbench.SurfaceRegistered{Surface: "tab-a", Kind: "element", Name: "core.layer.chip"})
	if err == nil || err.Error() != "core element core.layer.chip must be registered by core" {
		t.Fatalf("the surface registration of core.layer.chip gave %v", err)
	}
	if err := f.registry.RegisteredCore("tab-a", "element", "core.layer.chip"); err != nil {
		t.Fatal(err)
	}
	if got := f.registry.EntriesOf("tab-a"); !reflect.DeepEqual(got, []string{"element core.layer.chip"}) {
		t.Fatalf("tab-a holds %v, want element core.layer.chip", got)
	}
	if err := f.registry.RegisteredCore("tab-a", "element", "core.grid"); err == nil || err.Error() != "core does not register element core.grid for a surface" {
		t.Fatalf("the core registration of core.grid gave %v", err)
	}
}
