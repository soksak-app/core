// The file commands, the memory saver and the background sessions on the shell of a window: a request reaches them through the
// registry of the window, and the plane of the shown project is what they read.
package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestACommandThatAnswersLaterRepliesThroughTheRelay(t *testing.T) {
	r := registry(t)
	var answer func(any, error)
	r.CommandLater("core.file.place", func(params json.RawMessage, reply func(any, error)) { answer = reply })
	relay := newRelay(t, r)
	relay.requests.Deliver(map[string]any{"id": uint64(7), "method": "command.run", "params": json.RawMessage(`{"caller":{"kind":"outside"},"name":"core.file.place","params":{"name":"a.md"}}`)})
	relay.queue.run()
	select {
	case reply := <-relay.replies:
		t.Fatalf("the reply came before the answer: %s", reply)
	default:
	}
	answer(map[string]string{"path": "a.md"}, nil)
	equal(t, <-relay.replies, `{"id":7,"result":{"path":"a.md"}}`)
	relay.queue.run()
	code, text := relay.refused(relay.ask("command.run", `{"caller":{"kind":"outside"},"name":"core.file.place","params":{"name":3}}`))
	equal(t, code, workbench.InvalidParams)
	equal(t, text, "invalid params for core.file.place")
	list, err := r.Answer("exposure.list", nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	listed := false
	for _, row := range list.(map[string][]map[string]any)["commands"] {
		if row["name"] == "core.file.place" {
			listed = row["registered"].(bool)
		}
	}
	equal(t, listed, true)
}

// tabShell is a shell with its tab ports, over a host that also stores the tab state and answers the sidecar calls.
type tabShell struct {
	*shellFixture
	timers   *clock
	commits  int
	sidecar  chan string
	events   *stateEvents
	failed   []string
	keptPuts []string
	// building runs once in the next build of the window, after the view of the shell, as input that the platform delivers while the
	// window builds a frame (InBuild).
	building func()
	// sessionPuts holds the tab of each write of the stored sessions, sessionReads the tab of each read of them, and tabFilesRemoved the
	// surface of each removal of a folder of tab files.
	sessionPuts     []string
	sessionReads    []string
	tabFilesRemoved []string
	// reads counts the reads of the interaction state of a document region. While readGate is set, each read waits at it after it
	// counted itself, and readEntered receives the surface of each read that began.
	reads       atomic.Int32
	readGate    *gate
	readEntered chan string
}

func newTabShell(t *testing.T, stored *storedHost) *tabShell {
	t.Helper()
	return newTabShellWithState(t, stored, nil)
}

func newTabShellWithState(t *testing.T, stored *storedHost, refused error) *tabShell {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	f := &tabShell{shellFixture: &shellFixture{t: t, host: stored, pending: make(steps, 256)},
		readEntered: make(chan string, 16), timers: &clock{}, sidecar: make(chan string, 16), events: &stateEvents{}}
	table := stored.table()
	for name, call := range stored.extra {
		table[name] = call
	}
	base := table["workspace"]
	table["workspace"] = func(ctx context.Context, argument json.RawMessage) (any, error) {
		var request struct {
			Kind string
			Tab  string
		}
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		switch request.Kind {
		case "tabState":
			return stored.tabState, refused
		case "tabSession":
			f.sessionReads = append(f.sessionReads, request.Tab)
			return nil, nil
		case "tabSessions":
			return append([]string{}, stored.sessionTabs...), nil
		case "tabStatePut":
			f.keptPuts = append(f.keptPuts, string(argument))
			return 1, nil
		case "tabSessionPut":
			f.sessionPuts = append(f.sessionPuts, request.Tab)
			return 1, nil
		// The folders of tab files: the listing gives the surfaces that have one, and a removal takes the surface out of it.
		case "tabFiles":
			return append([]string{}, stored.tabFileSurfaces...), nil
		case "tabFilesRemove":
			f.tabFilesRemoved = append(f.tabFilesRemoved, request.Tab)
			stored.tabFileSurfaces = slices.DeleteFunc(stored.tabFileSurfaces, func(surface string) bool { return surface == request.Tab })
			return nil, nil
		}
		return base(ctx, argument)
	}
	record := func(name string) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			f.sidecar <- name + " " + string(argument)
			return nil, nil
		}
	}
	table["documentAttach"] = func(context.Context, json.RawMessage) (any, error) { return nil, nil }
	table["documentInteractionState"] = func(_ context.Context, argument json.RawMessage) (any, error) {
		var request struct{ Surface string }
		if err := json.Unmarshal(argument, &request); err != nil {
			return nil, err
		}
		f.reads.Add(1)
		if f.readGate != nil {
			f.readEntered <- request.Surface
			f.readGate.wait()
		}
		return "QUFBQQ==", nil
	}
	// A fixture that answers the sidecar calls itself, as the owned sessions need, keeps its own calls.
	for name, kind := range map[string]string{"sidecarListen": "listen", "sidecarSend": "send"} {
		if _, own := stored.extra[name]; !own {
			table[name] = record(kind)
		}
	}
	// A fixture without its own document has the plugin notes, which holds the tabs.
	installed := `{"plugins": [{"id": "notes", "package": "@scope/plugin-notes", "version": "1.0.0", "folder": "/installed/plugin", "manifest": {"maker": "acme", "id": "notes", "name": "노트", "description": "notes", "mark": "n", "icon": "<path d=\"M1 1h14\"/>",
			"surface": {"composition": {"kind": "view", "page": "ui/index.html"}, "params": {"type": "object", "properties": {"path": {"type": "string"}}}}}}]}`
	if stored.installed != "" {
		installed = stored.installed
	}
	shell, err := workbench.NewShell(workbench.ShellOptions{
		Now:       time.Now,
		Elements:  fixtureElements{f.shellFixture},
		Detaching: func() []string { return nil },
		Window: func() (workbench.WindowView, error) {
			return workbench.WindowView{Visible: true, Scale: 2, Width: stored.windowWidth(), Height: 800}, nil
		},
		Located:     func(string, string) {},
		Backdrop:    func(string) error { return nil },
		FirstScreen: func() {},
		OnScreen:    func(run func()) { run() },
		Element:     func(string) (uintptr, uintptr, bool) { return 0, 0, false },
		// The fixture draws no native view element, so no frame of it has a surface host to move in a layout transaction.
		OpenLayout:  func() (uint64, error) { return 0, nil },
		Declared:    declared,
		Calls:       workbench.NewCalls(table, f.pending.post),
		Environment: environmentOf(t, stored),
		Installed:   []byte(installed),
		Invalidate:  func() {},
		Post:        f.pending.post,
		Report:      func(line string) { f.lines = append(f.lines, line) },
		Reload:      func() { stored.reloads++ },
		Tabs: func(shell *workbench.Shell) workbench.TabPorts {
			return workbench.TabPorts{Plugins: func() []workbench.ShellPlugin {
				return []workbench.ShellPlugin{
					{ID: "notes", Opens: []string{"md"}, Unload: true},
					{ID: "session", Background: &workbench.BackgroundDeclaration{Sidecar: backgroundSidecar, Operation: "open"}},
				}
			},
				Surfaces:       workbench.SurfacesOf(shell),
				Enabled:        func() bool { return true },
				Delay:          func() int { return 120 },
				PluginSettings: func(string) map[string]any { return nil },
				Commit: func(answer func(error)) {
					f.commits++
					answer(nil)
				},
				Emit:  f.events.emit,
				Now:   func() int64 { return f.timers.now },
				After: f.timers.after}
		},
		Name:   windowName,
		Random: &f.ids,
	})
	if err != nil {
		t.Fatal(err)
	}
	f.shell = shell
	stored.barHeight = shell.ChromeBarHeight
	f.tester = ui.NewTester(func(c *ui.Context) {
		f.inView = true
		shell.View(c)
		f.inView = false
		if step := f.building; step != nil {
			f.building = nil
			step()
		}
	}, int(stored.windowWidth()), 800)
	// The search field of the settings menu draws its magnifier, as the shell fixture of the window does.
	f.tester.SetSystemSymbols(squareSymbols)
	shell.Start()
	if refused != nil || stored.startFails {
		f.pending.drain(t)
		f.tester.Frame()
		return f
	}
	f.settle()
	return f
}

func storedProject(tabs ...map[string]any) map[string]any {
	state := cardNode("main", tabs...)
	return map[string]any{"id": "prj-a", "named": 1, "title": "a", "root": "/a", "identity": "identity of /a", "color": "#ffb36b", "activeSpaceId": "spc-aaaaaa",
		"spaces": []map[string]any{{"id": "spc-aaaaaa", "title": "main", "layout": storedRoot(state)}}}
}

// attach attaches the document region "page" of the tab through the view call of its surface, as the page of the plugin does.
func (f *tabShell) attach(t *testing.T, tab string) {
	t.Helper()
	f.shell.Event("view-call", []any{map[string]any{"surface": tab, "plugin": "notes", "generation": 1, "id": 5, "command": "document.attach",
		"params": map[string]any{"name": "page"}}})
	f.settle()
	if !slices.Equal(workbench.SurfacesOf(f.shell).AttachedTabs(), []string{tab}) {
		t.Fatalf("the document region of %s is not attached", tab)
	}
}

func (f *tabShell) open(t *testing.T) {
	t.Helper()
	f.shell.Registry().RunLater("core.project.activate", json.RawMessage(`{"id":"prj-a"}`), func(_ any, err error) {
		if err != nil {
			t.Error(err)
		}
	})
	f.settle()
}

func (f *tabShell) run(t *testing.T, name, params string) any {
	t.Helper()
	var value any
	var failure error
	answered := false
	f.shell.Registry().RunLater(name, json.RawMessage(params), func(result any, err error) { value, failure, answered = result, err, true })
	f.settle()
	if !answered {
		t.Fatalf("%s did not answer", name)
	}
	if failure != nil {
		t.Fatal(failure)
	}
	return value
}

func tab(id, plugin string) map[string]any {
	return map[string]any{"id": id, "plugin": plugin, "title": id, "role": nil}
}

func TestCoreFileOpenAddsATabOfTheOpenerAndActivatesItTheNextTime(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}})
	f.open(t)
	opened := f.run(t, "core.file.open", `{"path":"docs/a.md"}`).(workbench.FileOpened)
	equal(t, opened.Card, "main")
	if !strings.HasPrefix(opened.Tab, "tab-") || opened.Tab == "tab-aaaaaa" {
		t.Fatalf("tab %s", opened.Tab)
	}
	if _, err := f.shell.Registry().Run("core.tab.select", json.RawMessage(`{"tab":"tab-aaaaaa"}`)); err != nil {
		t.Fatal(err)
	}
	again := f.run(t, "core.file.open", `{"path":"docs/a.md"}`).(workbench.FileOpened)
	equal(t, again, opened)
}

func TestCoreFileOpenWithoutAProjectIsRefused(t *testing.T) {
	f := newTabShell(t, &storedHost{})
	var failure error
	f.shell.Registry().RunLater("core.file.open", json.RawMessage(`{"path":"a.md"}`), func(_ any, err error) { failure = err })
	equal(t, message(failure), "this window shows no project")
}

// A tab of a space that left the screen is hidden for the memory saver, and showing the space shows it again.
func TestAChangeOfSpaceHidesAndShowsItsTabs(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}})
	f.open(t)
	shown := func() bool { return memoryTabs(t, f)["tab-aaaaaa"]["hiddenAt"] == nil }
	if !shown() {
		t.Fatalf("the tab is not shown: %v", memoryTabs(t, f))
	}
	f.shellFixture.run("core.space.add", nil)
	if shown() {
		t.Fatalf("a new space left the tab shown: %v", memoryTabs(t, f))
	}
	f.shellFixture.run("core.space.activate", map[string]any{"id": "spc-aaaaaa"})
	if !shown() {
		t.Fatalf("the space came back without its tab: %v", memoryTabs(t, f))
	}
}

func memoryTabs(t *testing.T, f *tabShell) map[string]map[string]any {
	t.Helper()
	status, err := f.shell.Registry().Read("core.tab.memory")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(status)
	if err != nil {
		t.Fatal(err)
	}
	var read struct {
		Enabled bool
		Tabs    []map[string]any
	}
	if err := json.Unmarshal(encoded, &read); err != nil {
		t.Fatal(err)
	}
	equal(t, read.Enabled, true)
	tabs := map[string]map[string]any{}
	for _, row := range read.Tabs {
		tabs[row["tab"].(string)] = row
	}
	return tabs
}

func TestTheMemorySaverReadsTheTabsOfThePlaneAndAShowRestoresAnUnloadedTab(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"), tab("tab-cccccc", "session"), tab("tab-dddddd", "other"))}})
	f.open(t)
	tabs := memoryTabs(t, f)
	equal(t, tabs["tab-aaaaaa"]["reasons"], []any{"shown"})
	equal(t, tabs["tab-bbbbbb"]["reasons"], []any{})
	equal(t, tabs["tab-cccccc"]["reasons"], []any{"background"})
	equal(t, tabs["tab-dddddd"]["reasons"], []any{"undeclared"})
	// A hidden tab of a declaring plugin that was never shown starts unloaded.
	equal(t, tabs["tab-bbbbbb"]["state"], "unloaded")
	equal(t, f.commits, 1)
	if _, err := f.shell.Registry().Run("core.tab.select", json.RawMessage(`{"tab":"tab-bbbbbb"}`)); err != nil {
		t.Fatal(err)
	}
	f.settle()
	// The restore ends when the placement holds the surface of the tab.
	equal(t, memoryTabs(t, f)["tab-bbbbbb"]["state"], "loaded")
	equal(t, f.sessionReads, []string{"tab-bbbbbb"})
	// The first tab is hidden now, and the delay unloads it.
	f.timers.tick(120 * minute)
	f.settle()
	equal(t, memoryTabs(t, f)["tab-aaaaaa"]["state"], "unloaded")
	var unloaded []string
	for _, event := range f.events.events {
		if event.name == "workbench.tab.unloaded" {
			unloaded = append(unloaded, event.fields["tab"].(string))
		}
	}
	equal(t, unloaded, []string{"tab-aaaaaa"})
}

// core.surfaces states that the memory saver unloaded a surface.
func TestTheSurfaceStatusStatesAnUnloadedSurface(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"))}})
	f.open(t)
	if _, err := f.shell.Registry().Run("core.tab.select", json.RawMessage(`{"tab":"tab-bbbbbb"}`)); err != nil {
		t.Fatal(err)
	}
	f.settle()
	f.timers.tick(120 * minute)
	f.settle()
	equal(t, memoryTabs(t, f)["tab-aaaaaa"]["state"], "unloaded")
	value, err := f.shell.Registry().Read("core.surfaces")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var surfaces []struct {
		Surface string `json:"surface"`
		State   string `json:"state"`
	}
	if err := json.Unmarshal(encoded, &surfaces); err != nil {
		t.Fatal(err)
	}
	states := map[string]string{}
	for _, surface := range surfaces {
		states[surface.Surface] = surface.State
	}
	equal(t, states, map[string]string{"tab-aaaaaa": "unloaded", "tab-bbbbbb": "loaded"})
}

func TestCoreTabKeepStoresTheMarkInTheTabStateStore(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"))}})
	f.open(t)
	f.run(t, "core.tab.keep", `{"tab":"tab-bbbbbb","keep":true}`)
	f.timers.tick(1000)
	f.settle()
	equal(t, f.keptPuts, []string{`{"entry":{"kept":true},"kind":"tabStatePut","tab":"tab-bbbbbb"}`})
	equal(t, memoryTabs(t, f)["tab-bbbbbb"]["reasons"], []any{"kept"})
}

func TestAClosedTabLosesItsEntryAfterTheLayoutIsStored(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"))}})
	f.open(t)
	f.run(t, "core.tab.keep", `{"tab":"tab-bbbbbb","keep":true}`)
	if _, err := f.shell.Registry().Run("core.tab.close", json.RawMessage(`{"tab":"tab-bbbbbb"}`)); err != nil {
		t.Fatal(err)
	}
	f.settle()
	f.timers.tick(1000)
	f.settle()
	equal(t, f.keptPuts, []string{`{"entry":null,"kind":"tabStatePut","tab":"tab-bbbbbb"}`})
	if _, known := memoryTabs(t, f)["tab-bbbbbb"]; known {
		t.Fatal("the closed tab stayed")
	}
}

func TestABackgroundTabOpensItsSessionWhenTheProjectIsShownAndAMessageReachesIt(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-cccccc", "session"))}})
	f.open(t)
	equal(t, <-f.sidecar, `listen {"id":"tab-cccccc","on":true,"sidecar":"`+backgroundSidecar+`"}`)
	f.settle()
	equal(t, <-f.sidecar, `send {"body":{"operation":"open"},"cids":[],"sidecar":"`+backgroundSidecar+`","surface":"tab-cccccc"}`)
	f.settle()
	f.shell.Event("sidecar-message", []any{map[string]any{"sidecar": backgroundSidecar, "surface": "tab-cccccc", "body": map[string]any{"event": "connection", "connected": true}}})
	f.settle()
	equal(t, <-f.sidecar, `send {"body":{"operation":"open"},"cids":[],"sidecar":"`+backgroundSidecar+`","surface":"tab-cccccc"}`)
	f.settle()
	decisions := []string{}
	for _, event := range f.events.events {
		if event.name == "workbench.background.session" {
			decisions = append(decisions, event.fields["action"].(string))
		}
	}
	equal(t, decisions, []string{"open", "reopen"})
	if _, err := f.shell.Registry().Run("core.tab.select", json.RawMessage(`{"tab":"tab-cccccc"}`)); err != nil {
		t.Fatal(err)
	}
	f.settle()
	equal(t, <-f.sidecar, `listen {"id":"tab-cccccc","on":false,"sidecar":"`+backgroundSidecar+`"}`)
	f.settle()
}

func TestASidecarFailureWithoutAHandlerIsShown(t *testing.T) {
	stored := &storedHost{}
	f := newTabShell(t, stored)
	f.shell.Event("sidecar-failure", []any{map[string]any{"sidecar": "fieldprobe", "surface": "tab-aaaaaa", "reason": "exited"}})
	f.pending.until(t, func() bool { return len(stored.written("workbench.record.error")) == 1 })
	record := stored.written("workbench.record.error")[0]["fields"].(map[string]any)
	if record["where"] != "workbench" || record["text"] != "sidecar fieldprobe failed for surface tab-aaaaaa: exited" {
		t.Fatalf("the record is %v", record)
	}
}

func TestAFailedOpenOfTheTabStateStoreIsShown(t *testing.T) {
	stored := &storedHost{}
	f := newTabShellWithState(t, stored, errors.New("tab-state.json: tab state format 2 is not 1"))
	if !showsError(f.tester, "tab-state.json: tab state format 2 is not 1") {
		t.Fatalf("the window shows %q", f.tester.Texts())
	}
	if !slices.Contains(stored.calls, "windowReady") {
		t.Fatalf("the window stayed unready: %v", stored.calls)
	}
}

func TestATimerOfTheTabPartsDoesNotRunAfterTheWindowClosed(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"), tab("tab-bbbbbb", "notes"))}})
	f.open(t)
	if _, err := f.shell.Registry().Run("core.tab.select", json.RawMessage(`{"tab":"tab-bbbbbb"}`)); err != nil {
		t.Fatal(err)
	}
	f.settle()
	f.shell.Closed()
	commits := f.commits
	f.timers.tick(120 * 60 * 1000)
	f.settle()
	equal(t, f.commits, commits)
}

// The window flushed its tab parts before it closed; a read of a session after the close is a host call of a window that is gone.
func TestAWindowThatClosedReadsNoSession(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}})
	f.open(t)
	f.attach(t, "tab-aaaaaa")
	reads := f.reads.Load()
	f.shell.Closed()
	f.settle()
	equal(t, f.reads.Load(), reads)
}

// A close request writes the sessions of the tabs before it closes the window: the read of a session is a host call of the window.
func TestACloseRequestClosesTheWindowAfterTheSessionsAreRead(t *testing.T) {
	f := newTabShell(t, &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}})
	f.open(t)
	f.attach(t, "tab-aaaaaa")
	f.readGate = newGate()
	reads := f.reads.Load()
	f.shell.Event("project-close-request", nil)
	f.settle()
	if surface := <-f.readEntered; surface != "tab-aaaaaa" {
		t.Fatalf("the close read the session of %s", surface)
	}
	if got := f.reads.Load() - reads; got != 1 {
		t.Fatalf("the close read %d sessions, want 1", got)
	}
	if f.host.called("windowClose") {
		t.Fatal("the window closed before the session of its tab was read")
	}
	f.readGate.open()
	f.settle()
	if !f.host.called("windowClose") {
		t.Fatalf("the window did not close after the read: %v", f.host.calls)
	}
}

// A change of the store gives the window the stored record of each project that it does not hold, so it opens the layout that another
// window or another environment stored, as readProjects of the page does.
func TestAStoreChangeAddsAProjectThatAnotherWindowStored(t *testing.T) {
	stored := &storedHost{common: map[string]any{"projectOpening": "tabs"}, projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}}
	f := newTabShell(t, stored)
	f.open(t)
	added := storedProject(tab("tab-dddddd", "notes"))
	added["id"], added["root"], added["identity"], added["title"] = "prj-b", "/b", "identity of /b", "b"
	stored.projects = append([]map[string]any{added}, stored.projects...)
	f.shell.Event("workspace-changed", nil)
	f.settle()
	var ids []string
	for _, project := range status[[]map[string]any](t, f.shellFixture, "core.projects") {
		ids = append(ids, project["id"].(string))
	}
	if want := []string{"prj-b", stored.projects[1]["id"].(string)}; !slices.Equal(ids, want) {
		t.Fatalf("core.projects lists %v, the store %v", ids, want)
	}
}

func TestAStoreChangeGivesTheStoredLayoutOfAProjectThatTheWindowDoesNotHold(t *testing.T) {
	other := storedProject(tab("tab-dddddd", "notes"))
	other["id"], other["root"], other["identity"] = "prj-b", "/b", "identity of /b"
	stored := &storedHost{common: map[string]any{"projectOpening": "tabs"}, projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes")), other}}
	f := newTabShell(t, stored)
	f.open(t)
	tabs := other["spaces"].([]map[string]any)[0]["layout"].(map[string]any)["state"].(map[string]any)["root"].(map[string]any)["data"].(map[string]any)
	tabs["tabs"] = []map[string]any{tab("tab-dddddd", "absent")}
	f.shell.Event("workspace-changed", nil)
	f.settle()
	f.run(t, "core.project.activate", `{"id":"prj-b"}`)
	for _, row := range status[[]map[string]any](t, f.shellFixture, "core.surfaces") {
		if row["surface"] == "tab-dddddd" {
			if row["plugin"] != "absent" || row["placeholder"] != "missing" {
				t.Fatalf("the stored tab opened as %v", row)
			}
			return
		}
	}
	t.Fatalf("the stored tab is not in core.surfaces %v", status[[]map[string]any](t, f.shellFixture, "core.surfaces"))
}
