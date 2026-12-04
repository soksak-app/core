// The tab actions that a plugin declares in tabActions (docs/spec/plugins.md#tab-actions): the workbench draws each action on every tab that
// it matches, reports the actions of each tab in core.grid and runs core.tab.action as core.layout.open of the declaring plugin in the card
// of the tab. The main page runs the same cases (docs/spec/host-contract.md#workbench-cases).
package workbench_test

import (
	"encoding/json"
	"reflect"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// programSchema is the schema of a status that carries the program state of a tab (docs/spec/program-state.md#declaration).
const programSchema = `{"type": ["object", "null"], "required": ["state"], "properties": {"state": {"type": "string", "enum": ["idle", "working", "blocked"]}, "pid": {"type": ["integer", "null"]}, "app": {"type": ["string", "null"]}}}`

// guiprobeEntry is the installed entry of the plugin that puts the action gui on the tabs of the category terminal whose program is
// claude-code or codex, and opens a tab of its own with the params {tab}.
const guiprobeEntry = `{"id": "guiprobe", "package": "@scope/plugin-guiprobe", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "guiprobe", "name": "GUI", "description": "guiprobe", "mark": "g", "icon": "<path d=\"M1 1h14\"/>",
		"surface": {"composition": {"kind": "view", "page": "ui/gui.html"}, "params": {"type": "object", "properties": {"tab": {"type": "string"}}}},
		"tabActions": [{"id": "gui", "label": "GUI", "on": {"category": "terminal", "apps": ["claude-code", "codex"]}, "open": {"params": {"tab": "$tab"}}}]}}`

// tabActionDocument is the installed document of the tab action cases: textprobe serves the category terminal and boxprobe the
// category web, each with a program status, and guiprobe declares the action.
func tabActionDocument(t *testing.T) string {
	t.Helper()
	document := installedWithSidebarPlugin
	for _, change := range [][2]string{
		{`"status": [{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}]`,
			`"status": [{"name": "textprobe.screen", "description": "the screen", "schema": {"type": "object", "properties": {}}}, {"name": "textprobe.program", "description": "the program", "schema": ` + programSchema + `}]`},
		{`"surface": {"menu": [{"title": "닫기", "command": "textprobe.close"}],`,
			`"categories": ["terminal"], "surface": {"program": "textprobe.program", "menu": [{"title": "닫기", "command": "textprobe.close"}],`},
		{`"surface": {"composition": {"kind": "view", "page": "ui/index.html"}}, "sections": [`,
			`"categories": ["web"], "exposes": {"status": [{"name": "boxprobe.program", "description": "the program", "schema": ` + programSchema + `}]}, "surface": {"program": "boxprobe.program", "composition": {"kind": "view", "page": "ui/index.html"}}, "sections": [`},
	} {
		changed := strings.Replace(document, change[0], change[1], 1)
		if changed == document {
			t.Fatalf("the installed document holds no %s", change[0])
		}
		document = changed
	}
	return strings.Replace(document, "\n]}", ",\n"+guiprobeEntry+"\n]}", 1)
}

// tabActionWindow is a window of the tab action cases with the textprobe tab and the boxprobe tab of the test environment.
type tabActionWindow struct {
	*viewRelay
	// terminal and other are the tab of textprobe and of boxprobe, and their cards.
	terminal, other, terminalCard, otherCard string
}

func newTabActionWindow(t *testing.T) *tabActionWindow {
	t.Helper()
	document := tabActionDocument(t)
	stored := &surfaceHost{storedHost: storedHost{installed: document}}
	// The tab ports give the window its layout operations, which core.tab.action runs.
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
	w := &tabActionWindow{viewRelay: newViewRelayWith(t, stored, document)}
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
func (w *tabActionWindow) viewCallOf(surface, plugin, command string, params any) {
	w.t.Helper()
	w.f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": command, "params": params}})
	w.f.settle()
	if reply := viewReply(w.t, w.stored, surface, command); reply["error"] != nil {
		w.t.Fatalf("view call %s of %s: %v", command, surface, reply["error"])
	}
}

// program registers the program status of plugin on the surface, answers the watch of the window and reports value.
func (w *tabActionWindow) program(surface, plugin, name string, value any, version int) {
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

// tabActionRead is an action of a tab of core.grid.
type tabActionRead struct {
	Action string `json:"action"`
	Label  string `json:"label"`
}

// actions are the actions of each tab of core.grid by tab id.
func (w *tabActionWindow) actions() map[string][]tabActionRead {
	w.t.Helper()
	var grid struct {
		Cards []struct {
			Tabs []struct {
				Tab     string           `json:"tab"`
				Actions *[]tabActionRead `json:"actions"`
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
	out := map[string][]tabActionRead{}
	for _, card := range grid.Cards {
		for _, tab := range card.Tabs {
			if tab.Actions == nil {
				w.t.Fatalf("core.grid reports no actions for tab %s", tab.Tab)
			}
			out[tab.Tab] = *tab.Actions
		}
	}
	return out
}

// buttons are the items of the drawn core.tab.action elements with their params.
func (w *tabActionWindow) buttons() []string {
	w.t.Helper()
	var items []string
	for item := range exposedAll(w.f.tester.ElementTree(), "core.tab.action") {
		items = append(items, item)
	}
	slices.Sort(items)
	return items
}

// contract: tab-action.matches-category-and-app
func TestATabActionStandsOnTheTabsOfItsCategoryAndApp(t *testing.T) {
	w := newTabActionWindow(t)
	gui := []tabActionRead{{Action: "guiprobe.gui", Label: "GUI"}}
	if got := w.actions(); len(got[w.terminal]) != 0 || len(got[w.other]) != 0 {
		t.Fatalf("a tab without a program state has the actions %v", got)
	}
	if got := w.buttons(); len(got) != 0 {
		t.Fatalf("the window draws the action buttons %v without a program state", got)
	}
	// Another program, and an app of a tab of another category, match no action.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "vim"}, 1)
	w.program(w.other, "boxprobe", "boxprobe.program", map[string]any{"state": "idle", "pid": 8, "app": "claude-code"}, 1)
	if got := w.actions(); len(got[w.terminal]) != 0 || len(got[w.other]) != 0 {
		t.Fatalf("a tab of another program or category has the actions %v", got)
	}
	// app null matches no action.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": nil}, 2)
	if got := w.actions(); len(got[w.terminal]) != 0 {
		t.Fatalf("a tab whose app is null has the actions %v", got[w.terminal])
	}
	// A listed app puts the action on the terminal tab, as a status member and as one button.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "working", "pid": 7, "app": "claude-code"}, 3)
	if got := w.actions(); !reflect.DeepEqual(got[w.terminal], gui) || len(got[w.other]) != 0 {
		t.Fatalf("the actions after claude-code are %v", got)
	}
	if got := w.buttons(); len(got) != 1 {
		t.Fatalf("the window draws the action buttons %v, want one", got)
	}
	// The button stands on the tab, between its name and its close button.
	tree := w.f.tester.ElementTree()
	button := exposedAll(tree, "core.tab.action")[w.buttons()[0]]
	tab, closing := exposedAll(tree, "core.card.tab")[w.terminal], exposedAll(tree, "core.card.tab-close")[w.terminal]
	if button.X < tab.X || button.X+button.W > closing.X || button.Y < tab.Y || button.Y+button.H > tab.Y+tab.H {
		t.Fatalf("the action button %v does not stand in the tab %v before its close button %v", button, tab, closing)
	}
	// The end of the program state removes the action.
	w.program(w.terminal, "textprobe", "textprobe.program", nil, 4)
	if got := w.actions(); len(got[w.terminal]) != 0 {
		t.Fatalf("the actions after the program ended are %v", got[w.terminal])
	}
	if got := w.buttons(); len(got) != 0 {
		t.Fatalf("the window draws the action buttons %v after the program ended", got)
	}
	// A press of the button runs core.tab.action with its tab and action, which opens a tab of guiprobe for the terminal tab.
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 5)
	w.f.click("core.tab.action", w.buttons()[0])
	f := &tabShell{shellFixture: w.f}
	if !strings.Contains(f.described(), `"plugin":"guiprobe","title":`) || !strings.Contains(f.described(), `"params":{"tab":"`+w.terminal+`"}`) {
		t.Fatalf("the press opened no tab of guiprobe for %s: %s", w.terminal, f.described())
	}
}

// contract: tab-action.opens-once
func TestATabActionOpensOneTabOfTheDeclaringPlugin(t *testing.T) {
	w := newTabActionWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	f := &tabShell{shellFixture: w.f}
	params := `{"tab":"` + w.terminal + `","action":"guiprobe.gui"}`
	answer, described := f.twice("core.tab.action", params)
	if answer["card"] != w.terminalCard || answer["tab"] == w.terminal {
		t.Fatalf("core.tab.action answered %v", answer)
	}
	opened := 0
	var visit func(node describedNode)
	visit = func(node describedNode) {
		for _, tab := range node.Tabs {
			if tab.Plugin != "guiprobe" {
				continue
			}
			opened++
			if node.Card != w.terminalCard || tab.Tab != answer["tab"] || !tab.Active || string(tab.Params) != `{"tab":"`+w.terminal+`"}` {
				t.Errorf("the tab of guiprobe is %+v in card %s", tab, node.Card)
			}
		}
		for _, child := range node.Children {
			visit(child)
		}
	}
	visit(*described.Root)
	if opened != 1 {
		t.Fatalf("the layout holds %d tabs of guiprobe, want 1", opened)
	}
	// After another tab is selected, the action selects the tab that it opened and adds none.
	if _, err := f.apply("core.layout.select", `{"tab":"`+w.terminal+`"}`); err != nil {
		t.Fatal(err)
	}
	again, err := f.apply("core.tab.action", params)
	if err != nil {
		t.Fatal(err)
	}
	if want := `{"card":"` + w.terminalCard + `","tab":"` + answer["tab"].(string) + `"}`; again != want {
		t.Fatalf("core.tab.action answered %s, want %s", again, want)
	}
}

// contract: tab-action.refusals
func TestATabActionRefusesATabThatItDoesNotMatch(t *testing.T) {
	w := newTabActionWindow(t)
	w.program(w.terminal, "textprobe", "textprobe.program", map[string]any{"state": "idle", "pid": 7, "app": "codex"}, 1)
	f := &tabShell{shellFixture: w.f}
	before := f.described()
	for _, c := range []struct{ params, want string }{
		{`{"tab":"` + w.other + `","action":"guiprobe.gui"}`, "tab action guiprobe.gui does not match tab " + w.other},
		{`{"tab":"` + w.terminal + `","action":"guiprobe.other"}`, "tab action guiprobe.other does not match tab " + w.terminal},
		{`{"tab":"` + w.terminal + `","action":"nothing.gui"}`, "tab action nothing.gui does not match tab " + w.terminal},
	} {
		if _, err := f.apply("core.tab.action", c.params); err == nil || err.Error() != c.want {
			t.Errorf("core.tab.action %s failed with %v, want %q", c.params, err, c.want)
		}
	}
	// A tab that is not in the shown space fails as core.layout.select fails for it.
	_, selectErr := f.apply("core.layout.select", `{"tab":"tab-zzzzzz"}`)
	_, actionErr := f.apply("core.tab.action", `{"tab":"tab-zzzzzz","action":"guiprobe.gui"}`)
	if selectErr == nil || actionErr == nil || selectErr.Error() != actionErr.Error() {
		t.Errorf("core.tab.action of an unknown tab failed with %v, core.layout.select with %v", actionErr, selectErr)
	}
	if after := f.described(); after != before {
		t.Fatalf("a refused core.tab.action changed the layout\n%s\nto\n%s", before, after)
	}
}
