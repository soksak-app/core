// The host of the spec surfaces (docs/spec/plugin-ui.md#messages, docs/spec/spec-renderer.md): the window mounts a spec tab of a plugin
// from its surface spec, serves the messages of its service at the next frame, draws the tree with the generated components and runs
// the events of its elements on the service with the drawn revision.
package workbench_test

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// specHostSpec is the surface spec main of boxprobe: a status text of the title of the state and a status button that opens it.
const specHostSpec = `{"kind": "statusBar", "expose": "boxprobe.bar", "props": {"size": [400, 24]}, "children": [
  {"kind": "statusText", "expose": "boxprobe.title", "props": {"color": "fg", "text": "/title"}},
  {"kind": "statusButton", "expose": "boxprobe.go", "props": {"label": "go"}, "press": {"command": "boxprobe.open", "params": {"title": "/title"}}}
]}`

// specHostDocument is specServiceDocument whose boxprobe declares the spec surface main in the folder dir.
func specHostDocument(t *testing.T, dir string) string {
	t.Helper()
	document := specServiceDocument(t)
	for _, change := range []struct{ from, to string }{
		{`"composition": {"kind": "spec", "ui": "main"}}`, `"composition": {"kind": "spec", "ui": "main"}}, "ui": {"vocabulary": "1.0", "surfaces": {"main": {"spec": "ui/main.json"}}}`},
		{`"package": "@scope/plugin-boxprobe", "version": "1.0.0", "folder": "/installed/plugin"`,
			`"package": "@scope/plugin-boxprobe", "version": "1.0.0", "folder": ` + jsonText(dir)},
	} {
		changed := strings.Replace(document, change.from, change.to, 1)
		if changed == document {
			t.Fatalf("the spec service document holds no %s", change.from)
		}
		document = changed
	}
	if err := os.MkdirAll(filepath.Join(dir, "ui"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "ui", "main.json"), []byte(specHostSpec), 0o644); err != nil {
		t.Fatal(err)
	}
	return document
}

// pushedOf returns the view events name pushed to surface so far.
func (r *viewRelay) pushedOf(surface, name string) []map[string]any {
	r.mu.Lock()
	defer r.mu.Unlock()
	var events []map[string]any
	for _, pushed := range r.pushed {
		if pushed["surface"] == surface && pushed["event"] == name {
			events = append(events, pushed)
		}
	}
	return events
}

func TestASpecSurfaceIsServedByItsServiceAndDrawnByTheGeneratedComponents(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	if reply := w.callOf(tab, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{}}); reply["error"] == nil ||
		reply["error"].(map[string]any)["message"] != "view call ui.state is served only to a service" {
		t.Fatalf("a view other than the service was served ui.state: %v", reply)
	}
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	mounted := w.pushedOf(boxService, "ui.mounted")
	if len(mounted) != 1 {
		t.Fatalf("the service received ui.mounted %v, want one", mounted)
	}
	if data, _ := mounted[0]["data"].(map[string]any); data["surface"] != tab || data["ui"] != "main" || data["revision"] != float64(0) {
		t.Fatalf("ui.mounted carries %v", mounted[0]["data"])
	}
	reply := w.callOf(boxService, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{"title": "hello"}})
	if !reflect.DeepEqual(reply["result"], map[string]any{"outcome": "applied", "current": float64(1)}) {
		t.Fatalf("ui.state replied %v", reply)
	}
	if reply := w.callOf(boxService, "boxprobe", "ui.state", map[string]any{"surface": "tab-none", "revision": 1, "state": map[string]any{}}); reply["error"] == nil ||
		reply["error"].(map[string]any)["message"] != "ui tab-none: not a mounted spec surface of boxprobe" {
		t.Fatalf("ui.state of a surface that is not mounted replied %v", reply)
	}
	title, ok := findNode(w.f.elementTree(), func(node ui.ElementNode) bool {
		exposed, _ := node.Key.(workbench.Exposed)
		return exposed.Name == "boxprobe.title"
	})
	if !ok {
		t.Fatal("the window draws no element boxprobe.title of the spec surface")
	}
	if !strings.Contains(nodeText(title), "hello") {
		t.Fatalf("boxprobe.title draws %q, want the title of the state", nodeText(title))
	}
	w.mustCall(boxService, "boxprobe", "runtime.command.register", map[string]any{"name": "boxprobe.open"})
	button, ok := findNode(w.f.elementTree(), func(node ui.ElementNode) bool {
		exposed, _ := node.Key.(workbench.Exposed)
		return exposed.Name == "boxprobe.go"
	})
	if !ok {
		t.Fatal("the window draws no element boxprobe.go of the spec surface")
	}
	w.f.tester.ClickAt(button.Bounds.X+2, button.Bounds.Y+2)
	request := w.request(0)
	if request["surface"] != boxService || request["command"] != "boxprobe.open" || !reflect.DeepEqual(request["params"], map[string]any{"title": "hello"}) ||
		!reflect.DeepEqual(request["caller"], map[string]any{"kind": "surface", "surface": tab}) ||
		!reflect.DeepEqual(request["ui"], map[string]any{"surface": tab, "revision": float64(1)}) {
		t.Fatalf("the press of boxprobe.go ran %v", request)
	}
}

// nodeText is the label and the text of node and of its descendants, in order.
func nodeText(node ui.ElementNode) string {
	text := node.Label + node.Text
	for _, child := range node.Children {
		text += nodeText(child)
	}
	return text
}

// specPresentedDocument is specHostDocument whose boxprobe declares the presentations of its surface.
func specPresentedDocument(t *testing.T, dir string, presentations string) string {
	t.Helper()
	document := specHostDocument(t, dir)
	from := `"surface": {"unload": {"format": 1, "maxBytes": 1024}, "composition": {"kind": "spec", "ui": "main"}}`
	changed := strings.Replace(document, from, `"surface": {"presentations": `+presentations+`, "unload": {"format": 1, "maxBytes": 1024}, "composition": {"kind": "spec", "ui": "main"}}`, 1)
	if changed == document {
		t.Fatalf("the spec host document holds no %s", from)
	}
	return changed
}

// cardOfTab is the card of the grid that holds tab.
func cardOfTab(t *testing.T, w *serviceWindow, tab string) string {
	t.Helper()
	for _, card := range status[gridRead](t, w.f, "core.grid").Cards {
		for _, each := range card.Tabs {
			if each.Tab == tab {
				return card.ID
			}
		}
	}
	t.Fatalf("no card holds the tab %s", tab)
	return ""
}

// drawnText is the text of the drawn element name, and false when the window draws none.
func drawnText(w *serviceWindow, name string) (string, bool) {
	node, ok := findNode(w.f.elementTree(), func(node ui.ElementNode) bool {
		exposed, _ := node.Key.(workbench.Exposed)
		return exposed.Name == name
	})
	return nodeText(node), ok
}

// A spec tab has no view: it is ready once its spec surface mounts, so neither core.surfaces nor its card status shows it loading.
func TestASpecTabIsReadyOnceItsSurfaceMounts(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	for _, row := range status[[]map[string]any](t, w.f, "core.surfaces") {
		if row["surface"] == tab && !reflect.DeepEqual(row["status"], map[string]any{"phase": "ready", "error": nil}) {
			t.Fatalf("core.surfaces shows the spec tab %v", row)
		}
	}
	// The window also holds a view tab of textprobe, whose card shows loading until its view is ready; the status line of the card of
	// the spec tab shows none.
	node, ok := exposedNode(w.f.tester.ElementTree(), "core.card.status", cardOfTab(t, w, tab))
	if !ok {
		t.Fatalf("the card of the spec tab %s draws no status line", tab)
	}
	if text := nodeText(node); strings.Contains(text, "불러오는 중") {
		t.Fatalf("the card status of the spec tab shows loading: %q", text)
	}
}

// A modal is a dialog surface, and a dialog stays a view until the top layer draws spec dialogs (docs/spec/plugin-ui.md#declaration), so
// the open of a modal of a plugin whose surface is a spec is refused.
func TestAModalOfASpecSurfaceIsRefused(t *testing.T) {
	// The open of a modal is a layout operation, which the shell registers with its tab ports.
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specPresentedDocument(t, t.TempDir(), `["tab", "modal"]`))
	tab := pluginTab(t, w.f, "boxprobe")
	err := w.f.runQuiet("core.layout.open", map[string]any{"card": cardOfTab(t, w, tab), "plugin": "boxprobe", "presentation": "modal"})
	if err == nil || err.Error() != "plugin boxprobe draws its surface from a spec, and a modal is a view" {
		t.Fatalf("the modal open of a spec surface ended with %v", err)
	}
}

// A layer seats the tab of its plugin as a card does, so the window draws the spec tree of a spec tab placed as a layer.
func TestASpecTabPlacedAsALayerDrawsItsTree(t *testing.T) {
	// The layer operations are layout operations, which the shell registers with its tab ports, as the tab overlay window gives them.
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specPresentedDocument(t, t.TempDir(), `["tab", "layer"]`))
	tab := pluginTab(t, w.f, "boxprobe")
	if err := w.f.runQuiet("core.layer.place", map[string]any{"tab": tab}); err != nil {
		t.Fatal(err)
	}
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	w.mustCall(boxService, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{"title": "layered"}})
	if text, ok := drawnText(w, "boxprobe.title"); !ok || !strings.Contains(text, "layered") {
		t.Fatalf("the layer of the spec tab draws boxprobe.title %q (%v)", text, ok)
	}
}

// A hidden tab keeps its surface, so a hidden spec tab stays mounted and the service is told of it.
func TestAHiddenSpecTabStaysMounted(t *testing.T) {
	// core.card.add-tab adds a second tab of the plugin to the card, where core.layout.open would select the equal first tab
	// (docs/spec/cli.md#acting-on-a-layout); the shell registers the card operations with its tab ports.
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specHostDocument(t, t.TempDir()))
	first := pluginTab(t, w.f, "boxprobe")
	if err := w.f.runQuiet("core.card.add-tab", map[string]any{"card": cardOfTab(t, w, first), "plugin": "boxprobe"}); err != nil {
		t.Fatal(err)
	}
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	surfaces := map[any]bool{}
	for _, mounted := range w.pushedOf(boxService, "ui.mounted") {
		data, _ := mounted["data"].(map[string]any)
		surfaces[data["surface"]] = true
	}
	if len(surfaces) != 2 || !surfaces[first] {
		t.Fatalf("ui.mounted names %v, want the hidden tab %s and the new one", surfaces, first)
	}
}

// When the service ends, its spec surfaces stay drawn and become inert: element.act on one of their elements is refused with the text
// of the protocol (docs/spec/plugin-ui.md#service-end).
func TestAnElementOfAnInertSpecSurfaceRefusesAnAct(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	w.mustCall(boxService, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{"title": "hello"}})
	if _, ok := drawnText(w, "boxprobe.go"); !ok {
		t.Fatal("the window draws no element boxprobe.go of the spec surface")
	}
	w.emit("view-process-ended", map[string]any{"surface": boxService, "generation": 1})
	w.ask(78, "element.act", `{"name": "boxprobe.go", "action": "click"}`)
	reply := w.answer(78)
	want := "element boxprobe.go of " + tab + " is inert: the service of boxprobe is not running"
	if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != want {
		t.Fatalf("element.act on an inert spec element replied %v, want %q", reply, want)
	}
}

// A spec surface has no view, so no syncSurfaces request holds it, shown or hidden, while the services of the window stay
// placed (docs/spec/spec-renderer.md#seats-without-a-view).
func TestASpecSurfaceIsNeverGivenToSyncSurfaces(t *testing.T) {
	// core.card.add-tab adds a second tab of the plugin to the card, where core.layout.open would select the equal first tab
	// (docs/spec/cli.md#acting-on-a-layout); the shell registers the card operations with its tab ports.
	stored := &surfaceHost{}
	stored.tabs = specTabPorts(&clock{})
	w := newServiceWindowOf(t, stored, specHostDocument(t, t.TempDir()))
	first := pluginTab(t, w.f, "boxprobe")
	if err := w.f.runQuiet("core.card.add-tab", map[string]any{"card": cardOfTab(t, w, first), "plugin": "boxprobe"}); err != nil {
		t.Fatal(err)
	}
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	// A spec surface draws its empty placeholder until the first applied ui.state (docs/spec/plugin-ui.md#surface-state).
	// The added tab is shown and the first is hidden, so the state goes to each mounted surface and the shown one draws it.
	for _, mounted := range w.pushedOf(boxService, "ui.mounted") {
		data, _ := mounted["data"].(map[string]any)
		w.mustCall(boxService, "boxprobe", "ui.state", map[string]any{"surface": data["surface"], "revision": 1, "state": map[string]any{"title": "hello"}})
	}
	if _, ok := drawnText(w, "boxprobe.title"); !ok {
		t.Fatal("the window draws no element boxprobe.title of the spec surface")
	}
	if !stored.holds(boxService) {
		t.Fatalf("the last syncSurfaces does not hold the service %s", boxService)
	}
	// The sections of boxprobe in the right sidebar are views (composition view), which the host holds; only the tabs are spec surfaces.
	spec := map[any]bool{}
	for _, mounted := range w.pushedOf(boxService, "ui.mounted") {
		data, _ := mounted["data"].(map[string]any)
		spec[data["surface"]] = true
	}
	if len(spec) != 2 || !spec[first] {
		t.Fatalf("ui.mounted names %v, want the hidden tab %s and the new one", spec, first)
	}
	for index, request := range stored.requests {
		for _, item := range request["surfaces"].([]any) {
			if surface := item.(map[string]any); spec[surface["id"]] {
				t.Fatalf("syncSurfaces %d holds the spec surface %v", index, surface["id"])
			}
		}
	}
}

// The window lists its spec tab in core.surfaces with the composition spec and no applied frame (docs/spec/exposure.md#plugin-processes).
// contract: surfaces.spec-row
func TestTheSurfacesStatusListsTheSpecTab(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	for _, row := range status[[]map[string]any](t, w.f, "core.surfaces") {
		if row["surface"] != tab {
			continue
		}
		if row["plugin"] != "boxprobe" || row["kind"] != "tab" || row["composition"] != "spec" || row["applied"] != nil {
			t.Fatalf("the row of the spec tab is %v", row)
		}
		return
	}
	t.Fatalf("core.surfaces does not list the spec tab %s", tab)
}

// A spec surface is one group of the window snapshot whose elements the window registered from its drawn tree, and once its service
// ends each item is inert (docs/spec/exposure.md#window-snapshot, docs/spec/plugin-ui.md#service-end).
func TestASpecSurfaceIsOneSnapshotGroupInertAfterItsService(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	w.mustCall(boxService, "boxprobe", "ui.state", map[string]any{"surface": tab, "revision": 1, "state": map[string]any{"title": "hello"}})
	if _, ok := drawnText(w, "boxprobe.go"); !ok {
		t.Fatal("the window draws no element boxprobe.go of the spec surface")
	}
	inertOf := func(id int) []any {
		w.ask(id, "exposure.snapshot", `{}`)
		reply := w.answer(id)
		result, _ := reply["result"].(map[string]any)
		groups, _ := result["groups"].([]any)
		for _, each := range groups {
			group, _ := each.(map[string]any)
			if group["surface"] != tab {
				continue
			}
			entries, _ := group["element"].([]any)
			for _, entry := range entries {
				if row, _ := entry.(map[string]any); row["name"] == "boxprobe.go" {
					var inert []any
					for _, item := range row["items"].([]any) {
						inert = append(inert, item.(map[string]any)["inert"])
					}
					return inert
				}
			}
			t.Fatalf("the group of %s lists no element boxprobe.go: %v", tab, group)
		}
		t.Fatalf("the snapshot has no group of %s: %v", tab, reply)
		return nil
	}
	if inert := inertOf(81); !reflect.DeepEqual(inert, []any{false}) {
		t.Fatalf("a live spec element snapshots inert %v", inert)
	}
	w.emit("view-process-ended", map[string]any{"surface": boxService, "generation": 1})
	if inert := inertOf(82); !reflect.DeepEqual(inert, []any{true}) {
		t.Fatalf("an element of an inert spec surface snapshots inert %v", inert)
	}
}

// A service asks for the start or the end of a drawn list with ui.scroll; a list that the surface does not draw and params of another
// form are refused (docs/spec/plugin-ui.md#messages).
func TestAServiceScrollsOnlyADrawnListOfItsSpecSurface(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	w.mustCall(boxService, "boxprobe", "ui.on", map[string]any{})
	for _, refused := range []struct {
		params map[string]any
		want   string
	}{
		{map[string]any{"surface": tab, "list": "lines", "to": "end"}, "ui " + tab + ": list lines is not drawn"},
		{map[string]any{"surface": tab, "list": "lines", "to": "middle"}, "view call ui.scroll params must be {surface, list, to} with to start or end"},
		{map[string]any{"surface": "tab-none", "list": "lines", "to": "end"}, "ui tab-none: not a mounted spec surface of boxprobe"},
	} {
		reply := w.callOf(boxService, "boxprobe", "ui.scroll", refused.params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != refused.want {
			t.Errorf("ui.scroll %v replied %v, want the error %q", refused.params, reply, refused.want)
		}
	}
	if reply := w.callOf(tab, "boxprobe", "ui.scroll", map[string]any{"surface": tab, "list": "lines", "to": "end"}); reply["error"] == nil ||
		reply["error"].(map[string]any)["message"] != "view call ui.scroll is served only to a service" {
		t.Fatalf("a view other than the service was served ui.scroll: %v", reply)
	}
}

// specTabPorts returns the tab ports of a spec window, with which the shell registers its layout operations, on the clock timers.
func specTabPorts(timers *clock) func(shell *workbench.Shell) workbench.TabPorts {
	return func(shell *workbench.Shell) workbench.TabPorts {
		return workbench.TabPorts{
			Plugins:        func() []workbench.ShellPlugin { return nil },
			Surfaces:       workbench.SurfacesOf(shell),
			Enabled:        func() bool { return false },
			Delay:          func() int { return 120 },
			PluginSettings: func(string) map[string]any { return nil },
			Commit:         func(answer func(error)) { answer(nil) },
			Emit:           func(string, string, map[string]any) {},
			Now:            func() int64 { return timers.now },
			After:          timers.after,
		}
	}
}

// A service subscribes to the view events of the plugin UI protocol through runtime.native.on, which the SDK of the service uses for
// them, and a view that is not a service is refused them (docs/spec/plugin-ui.md#messages, SPEC_EVENTS of view-answer.js).
func TestAServiceSubscribesToTheViewEventsOfThePluginUIProtocol(t *testing.T) {
	w := newServiceWindowOf(t, &surfaceHost{}, specHostDocument(t, t.TempDir()))
	tab := pluginTab(t, w.f, "boxprobe")
	for _, name := range []string{"ui.mounted", "ui.unmounted", "ui.rows", "ui.scrolled"} {
		w.mustCall(boxService, "boxprobe", "runtime.native.on", map[string]any{"name": name})
		reply := w.callOf(tab, "boxprobe", "runtime.native.on", map[string]any{"name": name})
		want := "native event " + name + " is served only to a service"
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != want {
			t.Fatalf("the tab subscribed to %s: %v, want %q", name, reply, want)
		}
	}
}
