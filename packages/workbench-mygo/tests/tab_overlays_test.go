// The tab overlays that a plugin declares in tabOverlays (docs/spec/plugins.md#tab-overlays): the workbench offers each overlay on every
// tab that it matches, draws the toggles of the shown tab of a card in its head, reports the overlays of each tab in core.grid and shows an
// overlay over its tab with core.tab.overlay, in the seat of the tab, while the tab stays the active tab of its card. The main page runs
// the same cases (docs/spec/host-contract.md#workbench-cases).
package workbench_test

import (
	"encoding/json"
	"image/color"
	"math"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// programSchema is the schema of a status that carries the program state of a tab (docs/spec/program-state.md#declaration).
const programSchema = `{"type": ["object", "null"], "required": ["state"], "properties": {"state": {"type": "string", "enum": ["idle", "working", "blocked"]}, "pid": {"type": ["integer", "null"]}, "app": {"type": ["string", "null"]}}}`

// guiprobeEntry is the installed entry of the plugin that draws only over the tabs of other plugins: the overlay gui over the tabs of the
// category terminal whose program is claude-code or codex, which keeps an overlay state, and the overlay log over every tab of the category
// terminal, which keeps none.
const guiprobeEntry = `{"id": "guiprobe", "package": "@scope/plugin-guiprobe", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "guiprobe", "name": "GUI", "description": "guiprobe", "mark": "g", "icon": "<path d=\"M1 1h14\"/>",
		"exposes": {"commands": [{"name": "guiprobe.run", "description": "A command of the overlay view.", "params": {"type": "object", "properties": {}}, "result": {"type": "null"}}]},
		"tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal", "apps": ["claude-code", "codex"]}, "state": {"format": 3, "maxBytes": 32}, "composition": {"kind": "view", "page": "ui/gui.html"}},
			{"id": "log", "label": "LOG", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "ui/log.html"}}]}}`

// tabOverlayDocument is the installed document of the tab overlay cases: textprobe serves the category terminal and boxprobe the
// category web, each with a program status, and guiprobe declares the overlays.
func tabOverlayDocument(t *testing.T) string {
	t.Helper()
	document := installedWithSidebarPlugin
	for _, change := range [][2]string{
		{`"status": [{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}]`,
			`"status": [{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}, {"name": "textprobe.program", "description": "the program", "schema": ` + programSchema + `}]`},
		{`"surface": {"menu": [{"title": "닫기", "command": "textprobe.close"}],`,
			`"categories": ["terminal"], "surface": {"program": "textprobe.program", "menu": [{"title": "닫기", "command": "textprobe.close"}],`},
		{`"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections": [`,
			`"categories": ["web"], "exposes": {"status": [{"name": "boxprobe.program", "description": "the program", "schema": ` + programSchema + `}]}, "surface": {"program": "boxprobe.program", "params": {"type": "object", "properties": {"url": {"type": "string"}}}, "composition": {"kind": "view", "page": "ui/index.html"}}, "sections": [`},
	} {
		changed := strings.Replace(document, change[0], change[1], 1)
		if changed == document {
			t.Fatalf("the installed document holds no %s", change[0])
		}
		document = changed
	}
	return strings.Replace(document, "\n]}", ",\n"+guiprobeEntry+"\n]}", 1)
}

// tabOverlayWindow is a window of the tab overlay cases with the textprobe tab and the boxprobe tab of the test environment.
type tabOverlayWindow struct {
	*viewRelay
	// terminal and other are the tab of textprobe and of boxprobe, and their cards.
	terminal, other, terminalCard, otherCard string
}

func newTabOverlayWindow(t *testing.T) *tabOverlayWindow {
	t.Helper()
	return newTabOverlayWindowOf(t, tabOverlayDocument(t))
}

// newTabOverlayWindowOf is newTabOverlayWindow with the installed document document.
func newTabOverlayWindowOf(t *testing.T, document string) *tabOverlayWindow {
	t.Helper()
	stored := &surfaceHost{storedHost: storedHost{installed: document}}
	// The tab ports give the window its layout operations.
	timers := &clock{}
	stored.tabs = func(shell *workbench.Shell) workbench.TabPorts {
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
	w := &tabOverlayWindow{viewRelay: newViewRelayWith(t, stored, document)}
	for _, card := range status[gridRead](t, w.f, "core.grid").Cards {
		for _, tab := range card.Tabs {
			switch tab.Plugin {
			case "textprobe":
				w.terminal, w.terminalCard = tab.Tab, card.ID
			case "boxprobe":
				w.other, w.otherCard = tab.Tab, card.ID
			}
		}
	}
	if w.terminal == "" || w.other == "" {
		t.Fatal("the window holds no tab of textprobe or of boxprobe")
	}
	return w
}

// viewCallOf makes a view call of the surface of plugin and fails when it is refused.
func (w *tabOverlayWindow) viewCallOf(surface, plugin, command string, params any) {
	w.t.Helper()
	w.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": command, "params": params}})
	w.f.settle()
	if reply := viewReply(w.t, w.stored, surface, command); reply["error"] != nil {
		w.t.Fatalf("view call %s of %s: %v", command, surface, reply["error"])
	}
}

// program registers the program status of plugin on the surface, answers the watch of the window and reports value.
func (w *tabOverlayWindow) program(surface, plugin, name string, value any, version int) {
	w.t.Helper()
	if version == 1 {
		w.viewCallOf(surface, plugin, "runtime.native.on", map[string]any{"name": "exposure-request"})
		w.viewCallOf(surface, plugin, "runtime.native.call", map[string]any{"name": "registered", "payload": map[string]any{"kind": "status", "name": name}})
		var watch map[string]any
		w.f.until(func() bool {
			w.mu.Lock()
			defer w.mu.Unlock()
			for _, each := range w.pushed {
				if data, ok := each["data"].(map[string]any); ok && each["surface"] == surface && data["method"] == "status.watch" {
					watch = data
				}
			}
			return watch != nil
		})
		w.viewCallOf(surface, plugin, "runtime.native.call", map[string]any{"name": "exposureReply", "payload": map[string]any{"id": watch["id"]}})
	}
	w.viewCallOf(surface, plugin, "runtime.native.call", map[string]any{"name": "changed", "payload": map[string]any{"name": name, "value": value, "version": version}})
	w.f.settle()
}

// tabOverlayRead is an overlay of a tab of core.grid.
type tabOverlayRead struct {
	Overlay string `json:"overlay"`
	Label   string `json:"label"`
	Shown   bool   `json:"shown"`
}

// overlays are the overlays of each tab of core.grid by tab id.
func (w *tabOverlayWindow) overlays() map[string][]tabOverlayRead {
	w.t.Helper()
	var grid struct {
		Cards []struct {
			Tabs []struct {
				Tab      string            `json:"tab"`
				Overlays *[]tabOverlayRead `json:"overlays"`
			} `json:"tabs"`
		} `json:"cards"`
	}
	value, err := w.f.shell.Registry().Read("core.grid")
	if err != nil {
		w.t.Fatal(err)
	}
	text, err := json.Marshal(value)
	if err != nil {
		w.t.Fatal(err)
	}
	if err := json.Unmarshal(text, &grid); err != nil {
		w.t.Fatal(err)
	}
	out := map[string][]tabOverlayRead{}
	for _, card := range grid.Cards {
		for _, tab := range card.Tabs {
			if tab.Overlays == nil {
				w.t.Fatalf("core.grid reports no overlays for tab %s", tab.Tab)
			}
			out[tab.Tab] = *tab.Overlays
		}
	}
	return out
}

// toggles are the items of the drawn core.tab.overlay elements, <tab>/<overlay>, in their order.
func (w *tabOverlayWindow) toggles() []string {
	w.t.Helper()
	var items []string
	for item := range exposedAll(w.f.tester.ElementTree(), "core.tab.overlay") {
		items = append(items, item)
	}
	slices.Sort(items)
	return items
}

// surfaces are the rows of core.surfaces by surface id.
func (w *tabOverlayWindow) surfaces() map[string]map[string]any {
	w.t.Helper()
	out := map[string]map[string]any{}
	for _, row := range status[[]map[string]any](w.t, w.f, "core.surfaces") {
		out[row["surface"].(string)] = row
	}
	return out
}

// storedOverlay is the member overlay of the tab id in the layout that the window stores, and whether the tab has it.
func (w *tabOverlayWindow) storedOverlay(id string) (any, bool) {
	w.t.Helper()
	return w.storedMember(id, "overlay")
}

// storedMember is the member of the tab id in the stored layout, and false for a tab that does not store it.
func (w *tabOverlayWindow) storedMember(id, member string) (any, bool) {
	w.t.Helper()
	f := &tabShell{shellFixture: w.f}
	text := mustJSON(w.t, f.storedLayout())
	var found any
	has := false
	var walk func(value any)
	walk = func(value any) {
		switch node := value.(type) {
		case map[string]any:
			if node["id"] == id && node["plugin"] != nil {
				found, has = node[member]
			}
			for _, child := range node {
				walk(child)
			}
		case []any:
			for _, child := range node {
				walk(child)
			}
		}
	}
	var value any
	if err := json.Unmarshal([]byte(text), &value); err != nil {
		w.t.Fatal(err)
	}
	walk(value)
	return found, has
}

// contract: tab-overlay.matches-category-and-app, tab-overlay.stays-after-the-program-ends
func TestATabOverlayIsOfferedOnTheTabsOfItsCategoryAndApp(t *testing.T) {
	w := newTabOverlayWindow(t)
	log := tabOverlayRead{Overlay: "guiprobe.log", Label: "LOG"}
	gui := tabOverlayRead{Overlay: "guiprobe.gui", Label: "GUI"}
	if got := w.overlays(); !reflect.DeepEqual(got[w.terminal], []tabOverlayRead{log}) || len(got[w.other]) != 0 {
		t.Fatalf("the overlays without a program state are %v", got)
	}
	if got := w.toggles(); !reflect.DeepEqual(got, []string{w.terminal + "/guiprobe.log"}) {
		t.Fatalf("the window draws the toggles %v without a program state", got)
	}
	// Another program, and an app of a tab of another category, match no overlay that names apps.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "vim"}, 1)
	w.program(w.other, "boxprobe", "boxprobe.program", map[string]any{"state": "idle", "pid": 8, "app": "claude-code"}, 1)
	if got := w.overlays(); !reflect.DeepEqual(got[w.terminal], []tabOverlayRead{log}) || len(got[w.other]) != 0 {
		t.Fatalf("the overlays of a tab of another program or category are %v", got)
	}
	// app null matches no listed app.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": nil}, 2)
	if got := w.overlays(); !reflect.DeepEqual(got[w.terminal], []tabOverlayRead{log}) {
		t.Fatalf("the overlays of a tab whose app is null are %v", got[w.terminal])
	}
	// A listed app offers the overlay on the terminal tab, as a status member and as a toggle of the head of its card.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "working", "pid": 7, "app": "claude-code"}, 3)
	if got := w.overlays(); !reflect.DeepEqual(got[w.terminal], []tabOverlayRead{gui, log}) || len(got[w.other]) != 0 {
		t.Fatalf("the overlays after claude-code are %v", got)
	}
	if got := w.toggles(); !reflect.DeepEqual(got, []string{w.terminal + "/guiprobe.gui", w.terminal + "/guiprobe.log"}) {
		t.Fatalf("the window draws the toggles %v", got)
	}
	// The toggles stand in the head of the card after its tab strip and before its tools, in their order, and no tab holds one.
	tree := w.f.tester.ElementTree()
	toggles := exposedAll(tree, "core.tab.overlay")
	first, second := toggles[w.terminal+"/guiprobe.gui"], toggles[w.terminal+"/guiprobe.log"]
	head := exposedAll(tree, "core.card.header")[w.terminalCard]
	tab := exposedAll(tree, "core.card.tab")[w.terminal]
	add := exposedAll(tree, "core.card.add")[w.terminalCard]
	if first.Y < head.Y || first.Y+first.H > head.Y+head.H || first.X < tab.X+tab.W || second.X <= first.X+first.W || second.X+second.W > add.X {
		t.Fatalf("the toggles %v %v do not stand in the head %v after the tab %v and before the tools %v", first, second, head, tab, add)
	}
	// The end of the program state keeps the overlay that matched the tab, which the tab stores, so the person still shows it; a tab that
	// no overlay matched stores none (docs/spec/plugins.md#tab-overlays).
	w.program(w.terminal, "textprobe", "textprobe.program", nil, 4)
	if got := w.overlays(); !reflect.DeepEqual(got[w.terminal], []tabOverlayRead{gui, log}) {
		t.Fatalf("the overlays after the program ended are %v", got[w.terminal])
	}
	if got := w.toggles(); !reflect.DeepEqual(got, []string{w.terminal + "/guiprobe.gui", w.terminal + "/guiprobe.log"}) {
		t.Fatalf("after the program ended the window draws the toggles %v", got)
	}
	if value, has := w.storedMember(w.terminal, "overlays"); !has || !reflect.DeepEqual(value, []any{"guiprobe.log", "guiprobe.gui"}) {
		t.Fatalf("the terminal tab stores the overlays %v (%v)", value, has)
	}
	if value, has := w.storedMember(w.other, "overlays"); has {
		t.Fatalf("a tab that no overlay matched stores the overlays %v", value)
	}
	// The head draws the toggles of the shown tab only: a tab of another category is shown in the card, and the terminal tab draws none.
	f := &tabShell{shellFixture: w.f}
	opened, err := f.apply("core.layout.open", `{"card":"`+w.terminalCard+`","plugin":"boxprobe"}`)
	if err != nil {
		t.Fatal(err)
	}
	var answer map[string]string
	if err := json.Unmarshal([]byte(opened), &answer); err != nil {
		t.Fatal(err)
	}
	if answer["tab"] == w.terminal {
		t.Fatalf("the open selected the terminal tab")
	}
	if got := w.toggles(); len(got) != 0 {
		t.Fatalf("with the tab of another category shown the window draws the toggles %v", got)
	}
}

// contract: tab-overlay.shows-over-tab
func TestATabOverlayShowsInTheSeatOfItsTab(t *testing.T) {
	w := newTabOverlayWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	f := &tabShell{shellFixture: w.f}
	surface := "overlay/" + w.terminal + "/guiprobe.gui"
	before := f.described()
	answer, _ := f.twice("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.gui","shown":true}`)
	if want := map[string]any{"tab": w.terminal, "overlay": "guiprobe.gui", "shown": true, "surface": surface}; !reflect.DeepEqual(answer, want) {
		t.Fatalf("core.tab.overlay answered %v, want %v", answer, want)
	}
	if after := f.described(); after != before {
		t.Fatalf("the show changed the layout\n%s\nto\n%s", before, after)
	}
	rows := w.surfaces()
	if row := rows[surface]; row == nil || row["kind"] != "overlay" || row["visible"] != true || row["plugin"] != "guiprobe" {
		t.Fatalf("core.surfaces lists the overlay as %v", row)
	}
	if row := rows[w.terminal]; row == nil || row["visible"] != false {
		t.Fatalf("core.surfaces lists the covered tab as %v", row)
	}
	placed := w.stored.lastSurfaces(t)
	start := placed[surface]["start"].(map[string]any)
	if !reflect.DeepEqual(start["params"], map[string]any{"tab": w.terminal}) || start["section"] != nil || start["dialog"] != nil {
		t.Fatalf("the overlay starts with %v", start)
	}
	if placed[w.terminal]["visible"] != false {
		t.Fatalf("the covered tab is placed as %v", placed[w.terminal])
	}
	if !reflect.DeepEqual(placed[w.terminal]["w"], placed[surface]["w"]) || !reflect.DeepEqual(placed[w.terminal]["h"], placed[surface]["h"]) {
		t.Fatalf("the covered tab %v does not keep the size of the seat %v", placed[w.terminal], placed[surface])
	}
	if got := w.overlays()[w.terminal]; !reflect.DeepEqual(got, []tabOverlayRead{{Overlay: "guiprobe.gui", Label: "GUI", Shown: true}, {Overlay: "guiprobe.log", Label: "LOG"}}) {
		t.Fatalf("core.grid reports the overlays %v", got)
	}
	if value, has := w.storedOverlay(w.terminal); !has || value != "guiprobe.gui" {
		t.Fatalf("the stored tab holds the overlay %v (%v)", value, has)
	}
	// One overlay of a tab is shown at a time.
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.log","shown":true}`); err != nil {
		t.Fatal(err)
	}
	if got := w.overlays()[w.terminal]; got[0].Shown || !got[1].Shown {
		t.Fatalf("after the show of log the overlays are %v", got)
	}
	rows = w.surfaces()
	if rows[surface]["visible"] != false || rows["overlay/"+w.terminal+"/guiprobe.log"]["visible"] != true {
		t.Fatalf("after the show of log core.surfaces lists %v and %v", rows[surface], rows["overlay/"+w.terminal+"/guiprobe.log"])
	}
	// A hide shows the tab again and keeps the overlay open; a press on its toggle shows it.
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.log","shown":false}`); err != nil {
		t.Fatal(err)
	}
	if rows = w.surfaces(); rows[w.terminal]["visible"] != true || rows["overlay/"+w.terminal+"/guiprobe.log"] == nil {
		t.Fatalf("after the hide core.surfaces lists %v", rows)
	}
	if _, has := w.storedOverlay(w.terminal); has {
		t.Fatal("a tab that shows itself stores an overlay")
	}
	w.f.click("core.tab.overlay", w.terminal+"/guiprobe.gui")
	if rows = w.surfaces(); rows[surface]["visible"] != true {
		t.Fatalf("after the press core.surfaces lists %v", rows[surface])
	}
	if f.described() != before {
		t.Fatal("the press changed the layout")
	}
	// The program of the tab ends: the open overlays stay overlays of the tab, and the shown one stays shown.
	w.program(w.terminal, "textprobe", "textprobe.program", nil, 2)
	if got := w.overlays()[w.terminal]; !reflect.DeepEqual(got, []tabOverlayRead{{Overlay: "guiprobe.gui", Label: "GUI", Shown: true}, {Overlay: "guiprobe.log", Label: "LOG"}}) {
		t.Fatalf("after the program ended the overlays are %v", got)
	}
	// The view of the overlay reports its page state under the overlay surface id, not under the id of its tab.
	if phase := w.surfaces()[surface]["status"]; !reflect.DeepEqual(phase, map[string]any{"phase": "loading", "error": nil}) {
		t.Fatalf("before its view answered the overlay has the state %v", phase)
	}
	w.viewCallOf(surface, "guiprobe", "runtime.native.on", map[string]any{"name": "exposure-request"})
	if phase := w.surfaces()[surface]["status"]; !reflect.DeepEqual(phase, map[string]any{"phase": "ready", "error": nil}) {
		t.Fatalf("after its view answered the overlay has the state %v", phase)
	}
	// The overlay is not a tab: the calls that present a tab are refused.
	w.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "guiprobe", "generation": 1, "id": 5, "command": "tab.title", "params": "x"}})
	w.f.settle()
	if reply := viewReply(t, w.stored, surface, "tab.title"); reply["error"] == nil || reply["error"].(map[string]any)["message"] != "view call tab.title is not served to a tab overlay" {
		t.Fatalf("the view call tab.title of the overlay answered %v", reply)
	}
	// The overlay closes with its tab.
	if _, err := f.apply("core.layout.close", `{"tab":"`+w.terminal+`"}`); err != nil {
		t.Fatal(err)
	}
	if rows = w.surfaces(); rows[surface] != nil || rows["overlay/"+w.terminal+"/guiprobe.log"] != nil {
		t.Fatalf("after the close of the tab core.surfaces lists %v", rows)
	}
}

// viewCallReply makes a view call of the surface of plugin and returns its reply.
func (w *tabOverlayWindow) viewCallReply(surface, plugin, command string, params any) map[string]any {
	w.t.Helper()
	w.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": command, "params": params}})
	w.f.settle()
	return viewReply(w.t, w.stored, surface, command)
}

// replyError is the message of the error of a view call reply, and "" for a reply without one.
func replyError(reply map[string]any) string {
	if failure, ok := reply["error"].(map[string]any); ok {
		message, _ := failure["message"].(string)
		return message
	}
	return ""
}

// A tab overlay that declares state keeps its overlay state in the entry of its surface id (docs/spec/plugins.md#overlay-state): the view
// writes and reads it with overlay.state.write and overlay.state.read, a value over maxBytes and a stored state of another format are
// refused, tab.state stays refused to the overlay, an overlay without state is refused both calls, and a tab is refused them.
// contract: tab-overlay.keeps-its-state
func TestATabOverlayKeepsItsStateInTheEntryOfItsSurface(t *testing.T) {
	w := newTabOverlayWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	f := &tabShell{shellFixture: w.f}
	gui := "overlay/" + w.terminal + "/guiprobe.gui"
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.gui","shown":true}`); err != nil {
		t.Fatal(err)
	}
	if reply := w.viewCallReply(gui, "guiprobe", "overlay.state.read", nil); replyError(reply) != "" || reply["result"] != nil {
		t.Fatalf("an overlay without an entry reads %v", reply)
	}
	if reply := w.viewCallReply(gui, "guiprobe", "overlay.state.write", map[string]any{"draft": "hi", "queue": []any{"a"}}); replyError(reply) != "" {
		t.Fatalf("the write answered %v", reply)
	}
	if reply := w.viewCallReply(gui, "guiprobe", "overlay.state.read", nil); replyError(reply) != "" ||
		!reflect.DeepEqual(reply["result"], map[string]any{"draft": "hi", "queue": []any{"a"}}) {
		t.Fatalf("the read answered %v", reply)
	}
	if got, want := replyError(w.viewCallReply(gui, "guiprobe", "overlay.state.write", map[string]any{"draft": strings.Repeat("x", 40)})),
		"tab overlay "+gui+" state of 52 bytes exceeds 32"; got != want {
		t.Fatalf("a write over maxBytes answered %q, want %q", got, want)
	}
	if reply := w.viewCallReply(gui, "guiprobe", "overlay.state.read", nil); !reflect.DeepEqual(reply["result"], map[string]any{"draft": "hi", "queue": []any{"a"}}) {
		t.Fatalf("after the refused write the read answered %v", reply)
	}
	if got, want := replyError(w.viewCallReply(gui, "guiprobe", "tab.state.read", nil)), "view call tab.state.read is not served to a tab overlay"; got != want {
		t.Fatalf("tab.state.read of the overlay answered %q, want %q", got, want)
	}
	log := "overlay/" + w.terminal + "/guiprobe.log"
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.log","shown":true}`); err != nil {
		t.Fatal(err)
	}
	for _, command := range []string{"overlay.state.read", "overlay.state.write"} {
		if got, want := replyError(w.viewCallReply(log, "guiprobe", command, map[string]any{})), "view call "+command+": the overlay state is not declared"; got != want {
			t.Fatalf("%s of an overlay without state answered %q, want %q", command, got, want)
		}
		if got, want := replyError(w.viewCallReply(w.terminal, "textprobe", command, map[string]any{})), "view call "+command+" is served to a tab overlay only"; got != want {
			t.Fatalf("%s of a tab answered %q, want %q", command, got, want)
		}
	}
}

// A tab overlay registers the statuses, commands and elements of its plugin on its surface, as a tab does
// (docs/spec/plugins.md#tab-overlays).
// contract: tab-overlay.registers-its-entries
func TestATabOverlayRegistersTheEntriesOfItsPlugin(t *testing.T) {
	w := newTabOverlayWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	f := &tabShell{shellFixture: w.f}
	gui := "overlay/" + w.terminal + "/guiprobe.gui"
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.gui","shown":true}`); err != nil {
		t.Fatal(err)
	}
	w.viewCallOf(gui, "guiprobe", "runtime.command.register", map[string]any{"name": "guiprobe.run"})
	exposes, _ := w.surfaces()[gui]["exposes"].([]any)
	if !slices.Contains(exposes, any("command guiprobe.run")) {
		t.Fatalf("the overlay surface exposes %v", exposes)
	}
}

// contract: tab-overlay.refusals
func TestATabOverlayRefusesATabThatItIsNotAnOverlayOf(t *testing.T) {
	w := newTabOverlayWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "bash"}, 1)
	f := &tabShell{shellFixture: w.f}
	before := f.described()
	for _, c := range []struct{ params, want string }{
		{`{"tab":"` + w.other + `","overlay":"guiprobe.gui","shown":true}`, "tab overlay guiprobe.gui does not match tab " + w.other},
		{`{"tab":"` + w.terminal + `","overlay":"guiprobe.gui","shown":true}`, "tab overlay guiprobe.gui does not match tab " + w.terminal},
		{`{"tab":"` + w.terminal + `","overlay":"guiprobe.none","shown":true}`, "tab overlay guiprobe.none does not match tab " + w.terminal},
		{`{"tab":"` + w.terminal + `","overlay":"otherprobe.gui","shown":false}`, "tab overlay otherprobe.gui does not match tab " + w.terminal},
	} {
		if _, err := f.apply("core.tab.overlay", c.params); err == nil || err.Error() != c.want {
			t.Errorf("core.tab.overlay %s failed with %v, want %q", c.params, err, c.want)
		}
	}
	// A tab that is not in the shown space fails as core.layout.select fails for it.
	_, selectErr := f.apply("core.layout.select", `{"tab":"tab-zzzzzz"}`)
	_, overlayErr := f.apply("core.tab.overlay", `{"tab":"tab-zzzzzz","overlay":"guiprobe.log","shown":true}`)
	if selectErr == nil || overlayErr == nil || selectErr.Error() != overlayErr.Error() {
		t.Errorf("core.tab.overlay of an unknown tab failed with %v, core.layout.select with %v", overlayErr, selectErr)
	}
	if after := f.described(); after != before {
		t.Fatalf("a refused core.tab.overlay changed the layout\n%s\nto\n%s", before, after)
	}
	if got := w.surfaces(); got["overlay/"+w.terminal+"/guiprobe.log"] != nil {
		t.Fatal("a refused core.tab.overlay opened an overlay")
	}
}

// A toggle has the frame of the workbench button: the border edge and the fill bg while its overlay is hidden, and the border rail and the
// fill chip-on over bg while its overlay is shown (docs/spec/plugins.md#tab-overlays).
func TestATabOverlayToggleIsAButtonThatIsPressedWhileItsOverlayIsShown(t *testing.T) {
	w := newTabOverlayWindow(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	// The shown toggle is rail mixed with bg at the mix step mix-3 of the scale, a percent.
	mix := declared.Scale.Steps(13, 10)["mix-3"] / 100
	palette := w.f.palette()
	rgba := func(c ui.Color) color.RGBA { return color.RGBA{R: c.R, G: c.G, B: c.B, A: c.A} }
	item := w.terminal + "/guiprobe.log"
	// The fill is read beside the left border, below the middle, where the label does not reach; the border at the middle of the left edge.
	look := func() (color.RGBA, color.RGBA) {
		w.f.settle()
		box := w.f.box("core.tab.overlay", item)
		return w.f.pixelOf(box.X+box.W-2.5, box.Y+box.H-3), w.f.pixelOf(box.X+0.5, box.Y+box.H/2)
	}
	fill, border := look()
	if !closeTo(fill, rgba(palette.Bg), 2) || !closeTo(border, rgba(palette.Edge), 2) {
		t.Fatalf("the hidden toggle has the fill %v and the border %v, want %v and %v", fill, border, palette.Bg, palette.Edge)
	}
	f := &tabShell{shellFixture: w.f}
	if _, err := f.apply("core.tab.overlay", `{"tab":"`+w.terminal+`","overlay":"guiprobe.log","shown":true}`); err != nil {
		t.Fatal(err)
	}
	// The pointer stays off the toggle, so the look is the shown state alone.
	fill, border = look()
	// color-mix in srgb of rail at mix-3 with bg.
	blend := func(a, b uint8) uint8 { return uint8(math.Round(float64(a)*mix + float64(b)*(1-mix))) }
	pressed := ui.Color{R: blend(palette.Rail.R, palette.Bg.R), G: blend(palette.Rail.G, palette.Bg.G), B: blend(palette.Rail.B, palette.Bg.B), A: blend(palette.Rail.A, palette.Bg.A)}
	if !closeTo(fill, rgba(pressed), 2) || !closeTo(border, rgba(palette.Rail), 2) {
		t.Fatalf("the pressed toggle has the fill %v and the border %v, want %v and %v", fill, border, pressed, palette.Rail)
	}
}

// The fold of a head counts the toggles with its lead: down to the minimum width of the card the toggles stand whole in the head, after
// the shown tab and before the tools, or fold into ⋯ before the tab drops, and the head folds its tabs and its tools before they meet
// the toggles (docs/spec/plugins.md#tab-overlays).
// contract: tab-overlay.folds-before-the-tab
func TestTheFoldOfAHeadKeepsTheRoomOfTheOverlayToggles(t *testing.T) {
	w := newTabOverlayWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "claude-code"}, 1)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	minimum, err := declared.CardMinimumWidth()
	if err != nil {
		t.Fatal(err)
	}
	grab, _ := declared.Metric("tab-grab-w")
	folds := map[string]bool{}
	actsOf := func() map[string]any {
		var grid struct {
			Cards []struct {
				ID   string         `json:"id"`
				Acts map[string]any `json:"acts"`
			} `json:"cards"`
		}
		if err := json.Unmarshal([]byte(w.f.status("core.grid")), &grid); err != nil {
			t.Fatal(err)
		}
		for _, card := range grid.Cards {
			if card.ID == w.terminalCard {
				return card.Acts
			}
		}
		t.Fatalf("core.grid has no card %s", w.terminalCard)
		return nil
	}
	// The head folds down to the minimum width of its card: no toggle stands outside the head or over the tab or the tools, and the tab
	// keeps its grab width (docs/spec/plugins.md#tab-overlays, docs/spec/example-model.md#card-tabs).
	folded := 0
	for width := 1400; width >= 200; width -= 10 {
		w.f.tester.SetSize(width, 700)
		w.f.settle()
		tree := w.f.tester.ElementTree()
		card := exposedAll(tree, "core.card")[w.terminalCard]
		if float64(card.W) < minimum {
			break
		}
		head := exposedAll(tree, "core.card.header")[w.terminalCard]
		acts := actsOf()
		folds[acts["fit"].(string)+"/"+acts["tools"].(string)+"/"+acts["overlays"].(string)] = true
		toggles := exposedAll(tree, "core.tab.overlay")
		first, last := toggles[w.terminal+"/guiprobe.gui"], toggles[w.terminal+"/guiprobe.log"]
		if acts["overlays"] == "menu" {
			folded = width
			if first.W > 0 || last.W > 0 {
				t.Fatalf("at the width %d the folded toggles are drawn: %v %v", width, first, last)
			}
		} else if first.W <= 0 || last.W <= 0 || first.X < head.X || last.X+last.W > head.X+head.W {
			t.Fatalf("at the width %d the toggles %v %v leave the head %v", width, first, last, head)
		}
		tab, shown := exposedAll(tree, "core.card.tab")[w.terminal]
		if !shown || float64(tab.W) < grab-0.5 || tab.X+tab.W > head.X+head.W {
			t.Fatalf("at the width %d (card %v) the tab %v does not keep its grab width in the head %v", width, card, tab, head)
		}
		if first.W > 0 && tab.X+tab.W > first.X+0.5 {
			t.Fatalf("at the width %d the tab %v meets the toggles %v", width, tab, first)
		}
		for name, item := range map[string]string{"core.card.add": w.terminalCard, "core.card.tools": w.terminalCard} {
			if tool, shown := exposedAll(tree, name)[item]; shown && tool.W > 0 {
				if (last.W > 0 && tool.X < last.X+last.W-0.5) || tool.X+tool.W > head.X+head.W+0.5 {
					t.Fatalf("at the width %d the tool %s %v meets the toggles %v or leaves the head %v", width, name, tool, last, head)
				}
			}
		}
	}
	if !folds["one/all/menu"] || len(folds) < 3 {
		t.Fatalf("the widths reached only the folds %v", folds)
	}
	// The ⋯ menu of the folded head lists the toggles first, under their tooltips, and the pick of one runs its command.
	w.f.tester.SetSize(folded, 700)
	w.f.settle()
	if _, err := w.f.shell.Registry().Run("core.card.tools", json.RawMessage(`{"card":"`+w.terminalCard+`"}`)); err != nil {
		t.Fatal(err)
	}
	w.f.settle()
	var picker struct {
		Items []struct {
			Name string `json:"name"`
		} `json:"items"`
	}
	if err := json.Unmarshal([]byte(w.f.status("core.picker")), &picker); err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, item := range picker.Items {
		names = append(names, item.Name)
	}
	if len(names) < 2 || names[0] != "GUI 보기" || names[1] != "LOG 보기" {
		t.Fatalf("the tool menu of the folded head lists %v", names)
	}
	if _, err := w.f.shell.Registry().Run("core.picker.pick", json.RawMessage(`{"index":0}`)); err != nil {
		t.Fatal(err)
	}
	w.f.settle()
	if row := w.surfaces()["overlay/"+w.terminal+"/guiprobe.gui"]; row == nil || row["visible"] != true {
		t.Fatalf("the pick of the toggle item shows the overlay as %v", row)
	}
}

// The offer stores the overlays of a tab of a layer without a home after a change of its program state, as on the tab of a card, and
// core.grid reports them for its entry of layers (docs/spec/plugins.md#tab-overlays, docs/spec/plugins.md#layers). The page and gpuikit
// run the same check (test/layer-overlays.test.mjs, tests/layer_overlays_test.rs).
func TestTheOfferStoresTheOverlaysOfALayerWithoutAHome(t *testing.T) {
	document := tabOverlayDocument(t)
	layered := strings.Replace(document, `"categories": ["terminal"], "surface": {"program": "textprobe.program",`,
		`"categories": ["terminal"], "surface": {"presentations": ["tab", "layer"], "program": "textprobe.program",`, 1)
	if layered == document {
		t.Fatal("the installed document holds no surface of textprobe")
	}
	w := newTabOverlayWindowOf(t, layered)
	w.f.answerText("core.layer.place", map[string]any{"tab": w.terminal})
	w.f.answerText("core.card.close", map[string]any{"card": w.terminalCard})
	var grid struct {
		Layers []struct {
			Tab      string           `json:"tab"`
			Overlays []tabOverlayRead `json:"overlays"`
		} `json:"layers"`
	}
	read := func() {
		t.Helper()
		value, err := w.f.shell.Registry().Read("core.grid")
		if err != nil {
			t.Fatal(err)
		}
		if err := json.Unmarshal([]byte(mustJSON(t, value)), &grid); err != nil {
			t.Fatal(err)
		}
	}
	read()
	if len(grid.Layers) != 1 || grid.Layers[0].Tab != w.terminal {
		t.Fatalf("after the close of its home card the layers of core.grid are %+v, want the tab %s", grid.Layers, w.terminal)
	}
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	read()
	want := []tabOverlayRead{{Overlay: "guiprobe.gui", Label: "GUI"}, {Overlay: "guiprobe.log", Label: "LOG"}}
	if len(grid.Layers) != 1 || !reflect.DeepEqual(grid.Layers[0].Overlays, want) {
		t.Fatalf("the layers of core.grid are %+v, want the overlays %v", grid.Layers, want)
	}
	value, err := w.f.shell.Registry().Read("core.layout")
	if err != nil {
		t.Fatal(err)
	}
	var stored struct {
		Layers []struct {
			ID       string   `json:"id"`
			Overlays []string `json:"overlays"`
		} `json:"layers"`
	}
	if err := json.Unmarshal([]byte(mustJSON(t, value)), &stored); err != nil {
		t.Fatal(err)
	}
	if len(stored.Layers) != 1 || !reflect.DeepEqual(stored.Layers[0].Overlays, []string{"guiprobe.gui", "guiprobe.log"}) {
		t.Fatalf("the stored layers of core.layout are %+v, want the overlays guiprobe.gui and guiprobe.log", stored.Layers)
	}
}
