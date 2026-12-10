// The service of a plugin (docs/spec/plugins.md#services): a view without presentation that each window that loads the plugin runs
// as the surface service/<window>/<plugin>, which answers the names of its plugin without a surface and follows the project of the
// window. The tests answer the workbench cases service.* of docs/spec/host-contract.md#workbench-cases.
package workbench_test

import (
	"context"
	"encoding/json"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The service surfaces of the window of a test shell, whose name is windowName.
const (
	boxService   = "service/" + windowName + "/boxprobe"
	fieldService = "service/" + windowName + "/fieldprobe"
)

// serviceDocument is installedWithSidebarPlugin in which boxprobe and fieldprobe declare a service: boxprobe with a tab surface and
// the command boxprobe.open, the status boxprobe.page and the element boxprobe.frame, fieldprobe with its sections and the command
// fieldprobe.open; textprobe lists fieldprobe in its dependencies.
func serviceDocument(t *testing.T) string {
	t.Helper()
	document := installedWithSidebarPlugin
	for _, change := range []struct{ from, to string }{
		{`"dependencies": {"@scope/sidecar-probe": "^1.0.0"}`, `"dependencies": {"@scope/sidecar-probe": "^1.0.0", "f": "^1.0.0"}`},
		{`"description": "fieldprobe", "sections"`, `"description": "fieldprobe", "service": {"page": "ui/service.html"}, ` +
			`"exposes": {"commands": [{"name": "fieldprobe.open", "description": "opens", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}]}, "sections"`},
		{`"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`, `"service": {"page": "ui/service.html"}, ` +
			`"exposes": {"status": [{"name": "boxprobe.page", "description": "the page", "schema": {"type": "string"}}], ` +
			`"commands": [{"name": "boxprobe.open", "description": "opens", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}], ` +
			`"element": [{"name": "boxprobe.frame", "description": "the frame"}]}, ` +
			`"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections"`},
	} {
		changed := strings.Replace(document, change.from, change.to, 1)
		if changed == document {
			t.Fatalf("the installed document holds no %s", change.from)
		}
		document = changed
	}
	return document
}

// serviceWindow is a window over serviceDocument whose host records each viewReload with the calls of the placements.
type serviceWindow struct {
	*viewRelay
	reloadMu sync.Mutex
	reloads  []string
}

func newServiceWindow(t *testing.T, stored *surfaceHost) *serviceWindow {
	t.Helper()
	return newServiceWindowOf(t, stored, serviceDocument(t))
}

// specServiceDocument is serviceDocument in which the tab surface of boxprobe is a spec surface with a tab state.
func specServiceDocument(t *testing.T) string {
	t.Helper()
	document := serviceDocument(t)
	from := `"element": [{"name": "boxprobe.frame", "description": "the frame"}]}, "surface": {"composition": {"kind": "view", "page": "ui/index.html"}}`
	to := `"element": [{"name": "boxprobe.frame", "description": "the frame"}]}, "surface": {"unload": {"format": 1, "maxBytes": 1024}, "composition": {"kind": "spec", "ui": "main"}}`
	changed := strings.Replace(document, from, to, 1)
	if changed == document {
		t.Fatalf("the service document holds no %s", from)
	}
	return changed
}

// newServiceWindowOf is a window over document whose host records each viewReload with the calls of the placements.
func newServiceWindowOf(t *testing.T, stored *surfaceHost, document string) *serviceWindow {
	t.Helper()
	return newServiceWindowWith(t, stored, document, nil)
}

// newServiceWindowWith is newServiceWindowOf whose host also answers the host calls of calls.
func newServiceWindowWith(t *testing.T, stored *surfaceHost, document string, calls map[string]workbench.HostCall) *serviceWindow {
	t.Helper()
	w := &serviceWindow{}
	stored.extra = map[string]workbench.HostCall{"viewReload": func(_ context.Context, argument json.RawMessage) (any, error) {
		var request struct {
			Surface string `json:"surface"`
		}
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		w.reloadMu.Lock()
		w.reloads = append(w.reloads, request.Surface)
		w.reloadMu.Unlock()
		stored.called("viewReload " + request.Surface)
		return nil, nil
	}}
	for name, call := range calls {
		stored.extra[name] = call
	}
	w.viewRelay = newViewRelayWith(t, stored, document)
	return w
}

// reloaded returns the surfaces of the viewReload calls so far.
func (w *serviceWindow) reloaded() []string {
	w.reloadMu.Lock()
	defer w.reloadMu.Unlock()
	return slices.Clone(w.reloads)
}

// callOf delivers a view call of the surface of plugin and returns its reply.
func (w *serviceWindow) callOf(surface, plugin, command string, params any) map[string]any {
	w.t.Helper()
	w.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": command, "params": params}})
	w.f.settle()
	return viewReply(w.t, w.stored, surface, command)
}

// mustCall is callOf for a call that the window serves.
func (w *serviceWindow) mustCall(surface, plugin, command string, params any) {
	w.t.Helper()
	if reply := w.callOf(surface, plugin, command, params); reply["error"] != nil {
		w.t.Fatalf("view call %s of %s: %v", command, surface, reply["error"])
	}
}

// surfaceRow returns the entry of surface in core.surfaces, or nil.
func surfaceRow(t *testing.T, f *shellFixture, surface string) map[string]any {
	t.Helper()
	for _, row := range status[[]map[string]any](t, f, "core.surfaces") {
		if row["surface"] == surface {
			return row
		}
	}
	return nil
}

// pluginTab returns the tab of plugin in core.grid.
func pluginTab(t *testing.T, f *shellFixture, plugin string) string {
	t.Helper()
	for _, card := range status[gridRead](t, f, "core.grid").Cards {
		for _, tab := range card.Tabs {
			if tab.Plugin == plugin {
				return tab.Tab
			}
		}
	}
	t.Fatalf("the window holds no tab of %s", plugin)
	return ""
}

// contract: service.one-per-window
func TestAWindowHoldsOneServiceOfAPluginOutsideTheLayout(t *testing.T) {
	stored := &surfaceHost{storedHost: storedHost{environment: withoutSidebars(t, environment(t))}}
	f := surfaceShellOn(t, serviceDocument(t), stored)
	held := 0
	for _, id := range stored.held {
		if strings.HasPrefix(id, "service/") && strings.HasSuffix(id, "/fieldprobe") {
			held++
		}
	}
	placed := stored.lastSurfaces(t)[fieldService]
	if held != 1 || placed == nil || placed["visible"] != false || placed["plugin"] != "fieldprobe" {
		t.Fatalf("the window holds %d services of fieldprobe, placed as %v", held, placed)
	}
	if composition, _ := json.Marshal(placed["composition"]); string(composition) != `{"kind":"view","page":"ui/service.html"}` {
		t.Fatalf("the service has the composition %s", composition)
	}
	start := placed["start"].(map[string]any)
	for name, want := range map[string]string{"params": `null`, "origin": `{"directory":null}`, "section": `null`, "dialog": `null`} {
		if got, _ := json.Marshal(start[name]); string(got) != want {
			t.Errorf("the service starts with %s %s, want %s", name, got, want)
		}
	}
	if project, _ := start["project"].(map[string]any); project == nil || project["root"] != "/work/alpha" {
		t.Errorf("the service starts with the project %v, want the project of the window", start["project"])
	}
	row := surfaceRow(t, f, fieldService)
	if row == nil || row["kind"] != "service" || row["visible"] != false || row["sidebar"] != nil || row["dialog"] != nil || row["plugin"] != "fieldprobe" {
		t.Fatalf("core.surfaces lists the service as %v", row)
	}
	for _, name := range []string{"core.grid", "core.layout", "core.sidebars"} {
		if text := f.status(name); strings.Contains(text, "service/") {
			t.Errorf("%s holds a service: %s", name, text)
		}
	}
	if surfaceRow(t, f, boxService) == nil {
		t.Errorf("the window holds no service of boxprobe beside its tab")
	}
}

// contract: service.answers-without-surface
func TestTheServiceAnswersTheNamesOfItsPluginWithoutASurface(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	tab := pluginTab(t, w.f, "boxprobe")
	for _, surface := range []string{boxService, tab} {
		w.mustCall(surface, "boxprobe", "runtime.native.on", map[string]any{"name": "exposure-request"})
		w.mustCall(surface, "boxprobe", "runtime.command.register", map[string]any{"name": "boxprobe.open"})
		w.mustCall(surface, "boxprobe", "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "boxprobe.page"}})
	}
	w.ask(9, "command.run", `{"caller":{"kind":"outside"},"name": "boxprobe.open", "params": {}}`)
	if request := w.request(0); request["surface"] != boxService {
		t.Fatalf("the command without a surface ran on %v, want the service", request["surface"])
	} else {
		w.emit("view-reply", map[string]any{"surface": boxService, "plugin": "boxprobe", "id": request["id"], "result": nil})
	}
	w.answer(9)
	w.ask(10, "command.run", `{"caller":{"kind":"outside"},"name": "boxprobe.open", "params": {}, "surface": "`+tab+`"}`)
	if request := w.request(1); request["surface"] != tab {
		t.Fatalf("the command that names the tab ran on %v", request["surface"])
	} else {
		w.emit("view-reply", map[string]any{"surface": tab, "plugin": "boxprobe", "id": request["id"], "result": nil})
	}
	w.answer(10)
	statusGet := func(id int, params string) string {
		t.Helper()
		w.ask(id, "status.get", params)
		var surface string
		var asked any
		w.f.until(func() bool {
			w.mu.Lock()
			defer w.mu.Unlock()
			for _, each := range w.pushed {
				if data, ok := each["data"].(map[string]any); ok && data["method"] == "status.get" {
					surface, _ = each["surface"].(string)
					asked = data["id"]
				}
			}
			return surface != ""
		})
		w.mu.Lock()
		w.pushed = nil
		w.mu.Unlock()
		w.mustCall(surface, "boxprobe", "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": asked, "result": "page"}})
		w.answer(id)
		return surface
	}
	if surface := statusGet(11, `{"name": "boxprobe.page"}`); surface != boxService {
		t.Fatalf("the status without a surface was asked of %s, want the service", surface)
	}
	if surface := statusGet(12, `{"name": "boxprobe.page", "surface": "`+tab+`"}`); surface != tab {
		t.Fatalf("the status that names the tab was asked of %s", surface)
	}
	// A view of another plugin takes the service of a dependency before its section.
	section := w.f.sectionOf("left", "fieldprobe.tree").SurfaceID
	for _, surface := range []string{section, fieldService} {
		w.mustCall(surface, "fieldprobe", "runtime.command.register", map[string]any{"name": "fieldprobe.open"})
	}
	caller := w.surface()
	w.f.shell.Event("view-call", []any{map[string]any{"surface": caller, "plugin": "textprobe", "generation": 1, "id": 6, "command": "fieldprobe.open", "params": map[string]any{}}})
	if request := w.request(2); request["surface"] != fieldService || request["command"] != "fieldprobe.open" {
		t.Fatalf("the call of a view of another plugin ran on %v, want the service before the section %s", request["surface"], section)
	}
}

// contract: service.refuses-presentation
func TestTheServiceRefusesTheCallsThatPresent(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	refused := func(command string, params any, want string) {
		t.Helper()
		reply := w.callOf(boxService, "boxprobe", command, params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != want {
			t.Errorf("view call %s of the service replied %v, want the error %q", command, reply, want)
		}
	}
	refused("runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "element", "name": "boxprobe.frame"}},
		"view call registered element boxprobe.frame is not served to a service")
	refused("tab.title", "page", "view call tab.title is not served to a service")
	refused("surface.menu", map[string]any{"x": 1, "y": 1}, "view call surface.menu is not served to a service")
	refused("runtime.dialog.open", map[string]any{"name": "edit"}, "view call runtime.dialog.open is not served to a service")
	w.mustCall(boxService, "boxprobe", "runtime.command.register", map[string]any{"name": "boxprobe.open"})
	w.mustCall(boxService, "boxprobe", "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "boxprobe.page"}})
	if entries := w.f.shell.Registry().EntriesOf(boxService); !reflect.DeepEqual(entries, []string{"command boxprobe.open", "status boxprobe.page"}) {
		t.Fatalf("the service holds the registrations %v", entries)
	}
}

// contract: service.serves-its-spec-surfaces
func TestTheServiceServesTheSpecSurfacesOfItsPlugin(t *testing.T) {
	// The tab state store opens with the tab ports of the shell.
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	w.mustCall(boxService, "boxprobe", "tab.state.write", map[string]any{"surface": tab, "state": map[string]any{"open": 2}})
	if reply := w.callOf(boxService, "boxprobe", "tab.state.read", map[string]any{"surface": tab}); !reflect.DeepEqual(reply["result"], map[string]any{"open": 2.0}) {
		t.Fatalf("the service read the tab state of the spec surface as %v", reply)
	}
	w.mustCall(boxService, "boxprobe", "runtime.native.call", map[string]any{"name": "registered",
		"payload": map[string]any{"kind": "status", "name": "boxprobe.page", "surface": tab}})
	if entries := w.f.shell.Registry().EntriesOf(tab); !slices.Contains(entries, "status boxprobe.page") {
		t.Fatalf("the spec surface holds the registrations %v", entries)
	}
	if entries := w.f.shell.Registry().EntriesOf(boxService); slices.Contains(entries, "status boxprobe.page") {
		t.Fatalf("the service holds the status of its spec surface: %v", entries)
	}
	refused := func(command string, params any, want string) {
		t.Helper()
		reply := w.callOf(boxService, "boxprobe", command, params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != want {
			t.Errorf("view call %s %v of the service replied %v, want the error %q", command, params, reply, want)
		}
	}
	refused("tab.state.read", map[string]any{"surface": "tab-none"}, "ui tab-none: not a mounted spec surface of boxprobe")
	refused("tab.params", map[string]any{"surface": "tab-none", "params": nil}, "ui tab-none: not a mounted spec surface of boxprobe")
	refused("tab.state.write", map[string]any{"surface": tab}, "view call tab.state.write takes only surface and state")
	refused("tab.state.read", nil, "view call tab.state.read is not served to a service")
	refused("runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": "boxprobe.page", "surface": "tab-none"}},
		"view call registered status boxprobe.page surface tab-none is not a spec surface of boxprobe")
	w.mustCall(boxService, "boxprobe", "tab.title", map[string]any{"surface": tab, "title": "Room"})
	w.mustCall(boxService, "boxprobe", "tab.keep", map[string]any{"surface": tab, "reason": "busy", "on": true})
	refused("tab.title", map[string]any{"surface": tab}, "view call tab.title takes only surface and title")
	refused("tab.keep", map[string]any{"surface": tab, "on": true}, "view call tab.keep takes only surface and reason and on")
	refused("tab.title", map[string]any{"surface": "tab-none", "title": "Room"}, "ui tab-none: not a mounted spec surface of boxprobe")
	refused("runtime.data.get", map[string]any{"surface": "tab-none", "key": "rooms"}, "ui tab-none: not a mounted spec surface of boxprobe")
	refused("runtime.data.on", map[string]any{"surface": "tab-none"}, "ui tab-none: not a mounted spec surface of boxprobe")
}

// contract: service.reload
func TestTheReloadOfAServiceRestartsItsView(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	before := len(w.reloaded())
	if answer := w.f.answerText("core.service.reload", map[string]string{"plugin": "boxprobe"}); answer != `{"surface":"`+boxService+`"}` {
		t.Fatalf("core.service.reload answered %s", answer)
	}
	if got := w.reloaded()[before:]; !slices.Equal(got, []string{boxService}) {
		t.Fatalf("the reload sent viewReload for %v, want the service", got)
	}
	if err := w.f.later("core.service.reload", map[string]string{"plugin": "textprobe"}); err == nil || err.Error() != "plugin textprobe has no service in this window" {
		t.Fatalf("the reload of a plugin without a service failed with %v", err)
	}
}

// A service whose view stopped its restarts shows the reason at the place service <plugin>, and the reload creates it again.
func TestAStoppedServiceShowsItsReasonAtItsPlace(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	reason := "the view failed 4 times within 300 seconds and is created again when core.service.reload runs"
	w.f.shell.Event("view-stopped", []any{map[string]any{"surface": boxService, "plugin": "boxprobe", "reason": reason}})
	if got, want := w.f.shownRecords(), []shownRecord{{"service boxprobe", reason}}; !slices.Equal(got, want) {
		t.Fatalf("the stopped service shows %q, want %q", got, want)
	}
	if row := surfaceRow(t, w.f, boxService); row == nil || !reflect.DeepEqual(row["status"], map[string]any{"phase": "error", "error": reason}) {
		t.Fatalf("core.surfaces lists the stopped service as %v", row)
	}
	w.f.answerText("core.service.reload", map[string]string{"plugin": "boxprobe"})
	if row := surfaceRow(t, w.f, boxService); row == nil || row["status"].(map[string]any)["phase"] == "error" {
		t.Fatalf("core.surfaces lists the reloaded service as %v", row)
	}
}

// contract: service.follows-the-project
func TestTheServiceRestartsWithTheProjectOfTheWindow(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	w.f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectOpening": "tabs"}, "scope": "common"})
	before := len(w.reloaded())
	w.f.run("core.home.open-path", map[string]string{"path": "/work/beta"})
	w.f.settle()
	placed := w.stored.lastSurfaces(t)[boxService]
	if placed == nil {
		t.Fatal("the window shows another project and holds no service")
	}
	if project, _ := placed["start"].(map[string]any)["project"].(map[string]any); project == nil || project["root"] != "/work/beta" {
		t.Fatalf("the service is placed with the project %v, want /work/beta", placed["start"])
	}
	if got := w.reloaded()[before:]; !slices.Contains(got, boxService) {
		t.Fatalf("the project change reloaded %v, want the service", got)
	}
	calls, _ := w.stored.calledNow()
	reload := strings.LastIndex(calls, "viewReload "+boxService)
	if present := strings.LastIndex(calls[:max(reload, 0)], "presentSurfaces"); reload < 0 || present < 0 {
		t.Fatalf("the service restarted before the placement of the new project: %s", calls)
	}
	if surfaceRow(t, w.f, boxService) == nil {
		t.Fatalf("core.surfaces lost the service after the project change")
	}
}

// Browsing the project home keeps the project of the window, as the main page keeps it, so the service keeps its start values and does not
// restart; a window that holds no project gives it the project null (docs/spec/plugins.md#services).
// contract: service.follows-the-project
func TestBrowsingTheHomeKeepsTheProjectOfTheService(t *testing.T) {
	w := newServiceWindow(t, &surfaceHost{})
	w.f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectOpening": "tabs"}, "scope": "common"})
	w.f.run("core.home.open-path", map[string]string{"path": "/work/beta"})
	w.f.settle()
	before := len(w.reloaded())
	w.f.run("core.home.show", map[string]any{})
	w.f.settle()
	if got := w.reloaded()[before:]; slices.Contains(got, boxService) {
		t.Fatalf("browsing the home reloaded %v, want no restart of the service", got)
	}
	placed := w.stored.lastSurfaces(t)[boxService]
	if project, _ := placed["start"].(map[string]any)["project"].(map[string]any); project == nil || project["root"] != "/work/beta" {
		t.Fatalf("browsing the home placed the service with %v, want the project /work/beta", placed["start"])
	}
}

// contract: service.ends-with-the-plugin
func TestTheServiceEndsWithThePlugin(t *testing.T) {
	// A change of the plugins starts the workbench of the window again, which reads the installed plugins that the change left: the
	// start without fieldprobe places no service of it, and the start with it again places it.
	stored := &surfaceHost{storedHost: storedHost{environment: withoutSidebars(t, environment(t))}}
	loaded := strings.Replace(installedWithSidebarPlugin, `"description": "fieldprobe", "sections"`, `"description": "fieldprobe", "service": {"page": "ui/service.html"}, "sections"`, 1)
	held := func(f *shellFixture) bool {
		t.Helper()
		_, placed := stored.lastSurfaces(t)[fieldService]
		listed := surfaceRow(t, f, fieldService) != nil
		if placed != listed {
			t.Fatalf("the service is placed %v and listed in core.surfaces %v", placed, listed)
		}
		return placed
	}
	if !held(surfaceShellOn(t, loaded, stored)) {
		t.Fatal("the window that loads fieldprobe holds no service of it")
	}
	if held(surfaceShellOn(t, removeEntry(t, loaded, "fieldprobe"), stored)) {
		t.Fatal("the window holds the service of the disabled plugin")
	}
	if !held(surfaceShellOn(t, loaded, stored)) {
		t.Fatal("the window that loads fieldprobe again holds no service of it")
	}
}

// removeEntry returns the installed document without the entry of plugin.
func removeEntry(t *testing.T, document, plugin string) string {
	t.Helper()
	var read map[string]any
	if err := json.Unmarshal([]byte(document), &read); err != nil {
		t.Fatal(err)
	}
	plugins := read["plugins"].([]any)
	kept := plugins[:0]
	for _, entry := range plugins {
		if entry.(map[string]any)["id"] != plugin {
			kept = append(kept, entry)
		}
	}
	if len(kept) == len(plugins) {
		t.Fatalf("the installed document has no entry of %s", plugin)
	}
	read["plugins"] = kept
	text, err := json.Marshal(read)
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

// A service names the tab files of a spec surface of its plugin with tab true and surface, as the page serves them; the host command
// names the spec surface, and surface without tab true or of no spec surface is refused before any host call
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
// contract: service.serves-its-spec-surfaces
func TestTheServiceNamesTheTabFilesOfItsSpecSurfaces(t *testing.T) {
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	var mu sync.Mutex
	var made []string
	record := func(name string) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			mu.Lock()
			made = append(made, name+" "+string(argument))
			mu.Unlock()
			return map[string]any{"offset": 0, "size": 2}, nil
		}
	}
	// newServiceWindowOf sets the host calls of extra, so the data file calls join them before the window starts.
	w := newServiceWindowWith(t, stored, specHostDocument(t, t.TempDir()), map[string]workbench.HostCall{
		"dataFileAppend": record("dataFileAppend"), "dataFileRemove": record("dataFileRemove")})
	tab := pluginTab(t, w.f, "boxprobe")
	w.mustCall(boxService, "boxprobe", "runtime.dataFile.append", map[string]any{"name": "room.jsonl", "text": "x\n", "tab": true, "surface": tab})
	w.mustCall(boxService, "boxprobe", "runtime.dataFile.remove", map[string]any{"name": "room.jsonl", "tab": true, "surface": tab})
	mu.Lock()
	got := slices.Clone(made)
	mu.Unlock()
	want := []string{
		`dataFileAppend {"name":"room.jsonl","surface":"` + tab + `","tab":true,"text":"x\n"}`,
		`dataFileRemove {"name":"room.jsonl","surface":"` + tab + `","tab":true}`,
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("the host calls of the service are %v, want %v", got, want)
	}
	refused := func(params any, want string) {
		t.Helper()
		reply := w.callOf(boxService, "boxprobe", "runtime.dataFile.append", params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != want {
			t.Errorf("the append %v of the service replied %v, want the error %q", params, reply, want)
		}
	}
	refused(map[string]any{"name": "room.jsonl", "text": "x\n", "surface": tab}, "view call runtime.dataFile.append takes surface only with tab true")
	refused(map[string]any{"name": "room.jsonl", "text": "x\n", "tab": true, "surface": "tab-none"}, "ui tab-none: not a mounted spec surface of boxprobe")
	mu.Lock()
	defer mu.Unlock()
	if len(made) != 2 {
		t.Fatalf("a refused call reached the host: %v", made)
	}
}
