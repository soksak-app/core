package workbench_test

// The services that a view of a plugin calls: its project data, the files dropped on it and its notices.

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// terminalSurface returns a surface of the plugin terminal, which the view calls of these tests name.
func terminalSurface(t *testing.T, stored *surfaceHost) string {
	t.Helper()
	for id, surface := range stored.lastSurfaces(t) {
		if surface["plugin"] == "textprobe" {
			return id
		}
	}
	t.Fatal("no surface of the plugin textprobe")
	return ""
}

// dataEvents returns the keys that the view events of surface report as changed.
func dataEvents(t *testing.T, stored *surfaceHost, surface string) []string {
	t.Helper()
	keys := []string{}
	for _, line := range stored.hostName {
		text, found := strings.CutPrefix(line, "viewEvent ")
		if !found {
			continue
		}
		var event struct {
			Surface string `json:"surface"`
			Event   string `json:"event"`
			Data    struct {
				Key string `json:"key"`
			} `json:"data"`
		}
		if err := json.Unmarshal([]byte(text), &event); err != nil {
			t.Fatal(err)
		}
		if event.Surface == surface && event.Event == "data" {
			keys = append(keys, event.Data.Key)
		}
	}
	return keys
}

func failure(t *testing.T, reply map[string]any) string {
	t.Helper()
	refused, ok := reply["error"].(map[string]any)
	if !ok {
		t.Fatalf("the reply %v is no refusal", reply)
	}
	return refused["message"].(string)
}

func storedData(t *testing.T, stored *surfaceHost) string {
	t.Helper()
	text, err := json.Marshal(stored.projects[0]["plugins"])
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

// contract: project-data.write.keeps-the-keys-before-it
func TestTwoWritesInARowKeepBothKeys(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	for id, write := range []map[string]any{{"key": "marks", "value": []string{"one"}}, {"key": "notes", "value": "two"}} {
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": id + 1, "command": "runtime.data.set", "params": write}})
	}
	f.settle()
	if got := storedData(t, stored); got != `{"textprobe":{"marks":{"format":1,"value":["one"]},"notes":{"format":2,"value":"two"}}}` {
		t.Fatalf("the project stores %s", got)
	}
}

// contract: project-data.replace.changed-value-writes-nothing
func TestTwoReplacesFromOneReadKeepTheFirstAndTheSecondAnswersFalse(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	for id, value := range []string{"first", "second"} {
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": id + 1,
			"command": "runtime.data.replace", "params": map[string]any{"key": "marks", "base": []string{"start"}, "value": []string{value}}}})
	}
	f.settle()
	answers := map[float64]any{}
	for _, reply := range stored.replies {
		answers[reply["id"].(float64)] = reply["result"]
	}
	if answers[1] != true || answers[2] != false {
		t.Fatalf("the replaces answer %v", answers)
	}
	if got := storedData(t, stored); !strings.Contains(got, `"value":["first"]`) {
		t.Fatalf("the project stores %s", got)
	}
}

// projectDataValues returns the stored values and bases that every host answers alike.
func projectDataValues(t *testing.T) []struct {
	Stored string `json:"stored"`
	Base   string `json:"base"`
	Same   bool   `json:"same"`
} {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "project-data", "values.json"))
	if err != nil {
		t.Fatal(err)
	}
	var values []struct {
		Stored string `json:"stored"`
		Base   string `json:"base"`
		Same   bool   `json:"same"`
	}
	if err := json.Unmarshal(text, &values); err != nil {
		t.Fatal(err)
	}
	return values
}

// storePoint stores the JSON text of a value of the key point, as the store answers it, and lets the window read it.
func storePoint(f *shellFixture, stored *surfaceHost, text string) {
	stored.projects[0]["plugins"] = map[string]any{"textprobe": map[string]any{"point": map[string]any{"format": 1, "value": json.RawMessage(text)}}}
	f.shell.Event("workspace-changed", nil)
	f.settle()
}

// contract: project-data.replace.compares-json-values
func TestAReplaceComparesJSONValuesWhateverTheFormOfTheirText(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	for _, value := range projectDataValues(t) {
		storePoint(f, stored, value.Stored)
		reply := viewCall(t, f, stored, surface, "runtime.data.replace", map[string]any{"key": "point", "base": json.RawMessage(value.Base), "value": map[string]any{"next": 1}})
		if reply["result"] != value.Same {
			t.Errorf("%s against %s: the reply is %v", value.Stored, value.Base, reply)
		}
	}
}

// contract: project-data.replace.read-value-is-its-base
func TestTheValueThatAReadAnsweredIsABaseThatAReplaceAccepts(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	for _, value := range projectDataValues(t) {
		storePoint(f, stored, value.Stored)
		read := viewCall(t, f, stored, surface, "runtime.data.get", map[string]any{"key": "point"})
		reply := viewCall(t, f, stored, surface, "runtime.data.replace", map[string]any{"key": "point", "base": read["result"], "value": map[string]any{"next": 1}})
		if reply["result"] != true {
			t.Errorf("%s: the reply is %v", value.Stored, reply)
		}
	}
}

// contract: project-data.replace.refusal-answers-the-view
func TestAStoreThatRefusesAReplaceAnswersTheViewAndKeepsTheValue(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	refused := errors.New("the disk is full")
	stored.failing = map[string]error{"workspace": refused}
	reply := viewCall(t, f, stored, surface, "runtime.data.replace", map[string]any{"key": "marks", "base": []string{"start"}, "value": []string{"lost"}})
	stored.failing = nil
	if got := failure(t, reply); got != refused.Error() {
		t.Fatalf("the replace is refused with %q", got)
	}
	reply = viewCall(t, f, stored, surface, "runtime.data.get", map[string]any{"key": "marks"})
	if text, _ := json.Marshal(reply["result"]); string(text) != `["start"]` {
		t.Fatalf("the reply is %v", reply)
	}
}

// contract: project-data.replace.requires-base
func TestAReplaceRequiresItsBase(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	reply := viewCall(t, f, stored, surface, "runtime.data.replace", map[string]any{"key": "marks", "value": []string{"next"}})
	if got := failure(t, reply); got != "view call runtime.data.replace requires base" {
		t.Fatalf("the replace is refused with %q", got)
	}
}

// contract: project-data.write.refusal-answers-the-view
func TestAStoreThatRefusesAWriteAnswersTheViewAndKeepsTheValue(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	refused := errors.New("the disk is full")
	stored.failing = map[string]error{"workspace": refused}
	reply := viewCall(t, f, stored, surface, "runtime.data.set", map[string]any{"key": "marks", "value": []string{"lost"}})
	stored.failing = nil
	if got := failure(t, reply); got != refused.Error() {
		t.Fatalf("the write is refused with %q", got)
	}
	reply = viewCall(t, f, stored, surface, "runtime.data.get", map[string]any{"key": "marks"})
	if text, _ := json.Marshal(reply["result"]); string(text) != `["start"]` {
		t.Fatalf("the reply is %v", reply)
	}
}

func TestAWriteOfAnotherWindowReachesTheViewsThatFollowTheData(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	viewCall(t, f, stored, surface, "runtime.data.on", nil)
	stored.projects[0]["plugins"] = map[string]any{"textprobe": map[string]any{"marks": map[string]any{"format": 1, "value": []string{"other"}}}}
	f.shell.Event("workspace-changed", nil)
	f.settle()
	if got := dataEvents(t, stored, surface); len(got) != 1 || got[0] != "marks" {
		t.Fatalf("the view heard %v", got)
	}
	reply := viewCall(t, f, stored, surface, "runtime.data.get", map[string]any{"key": "marks"})
	if text, _ := json.Marshal(reply["result"]); string(text) != `["other"]` {
		t.Fatalf("the reply is %v", reply)
	}
	f.shell.Event("workspace-changed", nil)
	f.settle()
	if got := dataEvents(t, stored, surface); len(got) != 1 {
		t.Fatalf("a store without a change was heard: %v", got)
	}
}

func dropText(t *testing.T, x, y float64) string {
	t.Helper()
	text, err := json.Marshal(map[string]any{"urls": []string{"file:///work/a.txt"}, "x": x, "y": y})
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

func dropStatus(t *testing.T, f *shellFixture) map[string]any {
	t.Helper()
	value, err := f.shell.Registry().Read("core.drop")
	if err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var status map[string]any
	if err := json.Unmarshal([]byte(text), &status); err != nil {
		t.Fatal(err)
	}
	return status
}

// droppedWith settles a drop that ended in a failure, which the shell writes to the application log.
func droppedWith(t *testing.T, f *shellFixture, line string) {
	t.Helper()
	f.pending.drain(t)
	if len(f.lines) != 1 || f.lines[0] != line {
		t.Fatalf("the shell reported %q", f.lines)
	}
	f.lines = nil
	f.settle()
}

func middle(surface map[string]any) (float64, float64) {
	return surface["x"].(float64) + surface["w"].(float64)/2, surface["y"].(float64) + surface["h"].(float64)/2
}

func TestAFileDroppedOnAViewRunsTheDropCommandOfItsPlugin(t *testing.T) {
	r := newViewRelay(t)
	f, stored := r.f, r.stored
	surface := terminalSurface(t, stored)
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.drop"})
	x, y := middle(stored.lastSurfaces(t)[surface])
	f.shell.Event("files-dropped", []any{dropText(t, x, y)})
	request := r.request(0)
	if request["surface"] != surface || request["command"] != "textprobe.drop" {
		t.Fatalf("the view took %v", request)
	}
	if text, _ := json.Marshal(request["params"]); string(text) != `{"urls":["file:///work/a.txt"]}` {
		t.Fatalf("the command took %s", text)
	}
	f.shell.Event("view-reply", []any{map[string]any{"surface": surface, "id": request["id"], "result": nil}})
	var status map[string]any
	f.until(func() bool {
		status = dropStatus(t, f)
		return status["command"] != nil
	})
	if status["surface"] != surface || status["command"] != "textprobe.drop" || status["error"] != nil || status["x"] != x {
		t.Fatalf("core.drop is %v", status)
	}
}

func TestADropOutsideEveryViewIsRecordedAsItsReason(t *testing.T) {
	f, _ := surfaceShell(t)
	f.shell.Event("files-dropped", []any{dropText(t, 1, 1)})
	droppedWith(t, f, "drop: no surface is under the drop point")
	if status := dropStatus(t, f); status["error"] != "no surface is under the drop point" || status["surface"] != nil {
		t.Fatalf("core.drop is %v", status)
	}
}

func TestADropOfTextThatIsNoDropIsRecordedAsItsReason(t *testing.T) {
	f, _ := surfaceShell(t)
	f.shell.Event("files-dropped", []any{`{"urls":[],"x":1,"y":1}`})
	droppedWith(t, f, "drop: the application sent an invalid file drop")
	if status := dropStatus(t, f); status["error"] != "the application sent an invalid file drop" {
		t.Fatalf("core.drop is %v", status)
	}
}

func TestADropOnAViewWhosePluginDeclaresNoDropIsRecordedAsItsReason(t *testing.T) {
	f, stored := surfaceShellOf(t, strings.ReplaceAll(installedDocument, `"drop": "textprobe.drop", `, ""))
	x, y := middle(stored.lastSurfaces(t)[terminalSurface(t, stored)])
	f.shell.Event("files-dropped", []any{dropText(t, x, y)})
	droppedWith(t, f, "drop: plugin textprobe declares no drop command")
	if status := dropStatus(t, f); status["error"] != "plugin textprobe declares no drop command" {
		t.Fatalf("core.drop is %v", status)
	}
}

// otherCard splits the focused card, so that the view of the first card is not visible as a notice sees it.
func otherCard(t *testing.T, f *shellFixture, stored *surfaceHost) string {
	t.Helper()
	surface := terminalSurface(t, stored)
	f.run("core.card.split", map[string]string{"card": f.tabbedCards()[0], "side": "right", "plugin": "textprobe"})
	f.run("core.card.focus", map[string]string{"card": f.tabbedCards()[1]})
	return surface
}

func notifications(t *testing.T, f *shellFixture) map[string]any {
	t.Helper()
	value, err := f.shell.Registry().Read("core.notifications")
	if err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var status map[string]any
	if err := json.Unmarshal([]byte(text), &status); err != nil {
		t.Fatal(err)
	}
	return status
}

// activeOfFocused is the card that core.grid reports focused and its active tab.
func activeOfFocused(t *testing.T, f *shellFixture) (string, string) {
	t.Helper()
	value, err := f.shell.Registry().Read("core.grid")
	if err != nil {
		t.Fatal(err)
	}
	grid, _ := jsonOf(t, value).(map[string]any)
	cards, _ := grid["cards"].([]any)
	for _, entry := range cards {
		card, _ := entry.(map[string]any)
		if card["focused"] == true {
			id, _ := card["id"].(string)
			active, _ := card["active"].(string) // silent: a card without an active tab reports null.
			return id, active
		}
	}
	return "", ""
}

func hostCalls(stored *surfaceHost, name string) []string {
	calls := []string{}
	for _, line := range stored.hostName {
		if text, found := strings.CutPrefix(line, name+" "); found {
			calls = append(calls, text)
		}
	}
	return calls
}

// cardNotice returns the notice that core.grid reports for the card that holds the tab, or nil.
func cardNotice(t *testing.T, f *shellFixture, tab string) map[string]any {
	t.Helper()
	var grid struct {
		Cards []struct {
			Notice map[string]any `json:"notice"`
			Tabs   []struct {
				Tab string `json:"tab"`
			} `json:"tabs"`
		} `json:"cards"`
	}
	if err := json.Unmarshal([]byte(f.status("core.grid")), &grid); err != nil {
		t.Fatal(err)
	}
	for _, card := range grid.Cards {
		for _, item := range card.Tabs {
			if item.Tab == tab {
				return card.Notice
			}
		}
	}
	t.Fatalf("no card of core.grid holds the tab %s", tab)
	return nil
}

// tab.notify gives the card of the tab a notice and answers its id, for a tab in view and for a tab out of view
// (docs/spec/plugins.md#tab-reports, docs/spec/notifications.md#plugin-notices).
func TestATabNoticeShowsOnTheCardOfItsTab(t *testing.T) {
	f, stored := surfaceShell(t)
	visible := terminalSurface(t, stored)
	hidden := otherCard(t, f, stored)
	for surface, title := range map[string]string{visible: "seen", hidden: "look"} {
		reply := viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": title})
		id, ok := reply["result"].(string)
		if !ok || id == "" {
			t.Fatalf("the reply of tab.notify is %v, want the id of the notice", reply)
		}
		if notice := cardNotice(t, f, surface); notice == nil || notice["title"] != title || notice["kind"] != "info" || notice["id"] != id {
			t.Fatalf("the card of %s reports the notice %v, want %s %s", surface, notice, id, title)
		}
	}
	if got := hostCalls(stored, "notify"); len(got) != 0 {
		t.Fatalf("a notice without system reached the notification center: %v", got)
	}
}

func TestASystemNoticeOfTheVisibleTabPostsNothing(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	if reply := viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "success", "title": "done", "system": true}); reply["error"] != nil {
		t.Fatalf("the reply is %v", reply)
	}
	if got := hostCalls(stored, "notify"); len(got) != 0 {
		t.Fatalf("the visible tab posted %v", got)
	}
}

// A system notice of a tab out of view is posted with the text of the notice as its body, once, and is removed when its tab is
// shown (docs/spec/plugins.md#tab-reports). The host refuses a line break, so the title and the text are not joined.
func TestASystemNoticeIsPostedAndLeavesWhenItsTabIsShown(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := otherCard(t, f, stored)
	notice := map[string]any{"kind": "info", "title": "build", "text": "the build ended", "system": true}
	viewCall(t, f, stored, surface, "tab.notify", notice)
	posted := hostCalls(stored, "notify")
	if len(posted) != 1 || !strings.Contains(posted[0], `"surface":"`+surface+`"`) || !strings.Contains(posted[0], `"body":"the build ended"`) {
		t.Fatalf("the host took %v", posted)
	}
	viewCall(t, f, stored, surface, "tab.notify", notice)
	if got := hostCalls(stored, "notify"); len(got) != 1 {
		t.Fatalf("the same notice is posted again: %v", got)
	}
	f.shell.Event("notification-posted", []any{map[string]any{"surface": surface}})
	f.settle()
	if status := notifications(t, f); len(status["posted"].([]any)) != 1 {
		t.Fatalf("core.notifications is %v", status)
	}
	f.run("core.card.focus", map[string]string{"card": f.tabbedCards()[0]})
	f.settle()
	if got := hostCalls(stored, "notificationRemove"); len(got) != 1 || !strings.Contains(got[0], surface) {
		t.Fatalf("the host removed %v", got)
	}
	if status := notifications(t, f); len(status["posted"].([]any)) != 0 {
		t.Fatalf("core.notifications is %v", status)
	}
}

// A later notice of the tab without system replaces its system notice, which removes the notification (docs/spec/plugins.md#tab-reports).
func TestALaterNoticeReplacesTheSystemNoticeOfItsTab(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := otherCard(t, f, stored)
	viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": "build", "system": true})
	viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": "plain"})
	if got := hostCalls(stored, "notificationRemove"); len(got) != 1 || !strings.Contains(got[0], surface) {
		t.Fatalf("the host removed %v", got)
	}
}

// Pressing the notification of a tab selects the tab and focuses its card; a key that no tab holds is the notification of a plugin, whose
// activation selects no tab and is no error (docs/spec/notifications.md#plugin-notices, as system-notifications.test.mjs of the page).
func TestPressingANotificationSelectsItsTab(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := otherCard(t, f, stored)
	held := f.tabbedCards()[0]
	f.shell.Event("notification-activated", []any{map[string]any{"surface": surface}})
	f.settle()
	if card, active := activeOfFocused(t, f); card != held || active != surface {
		t.Fatalf("the activation focused %s with the tab %s, want %s with %s", card, active, held, surface)
	}
	f.shell.Event("notification-activated", []any{map[string]any{"surface": "probe"}})
	f.settle()
	if status := notifications(t, f); status["error"] != nil {
		t.Fatalf("core.notifications is %v", status)
	}
	if card, active := activeOfFocused(t, f); card != held || active != surface {
		t.Fatalf("the activation of a plugin notification focused %s with the tab %s", card, active)
	}
	f.shell.Event("notification-state", []any{map[string]any{"authorization": "denied"}})
	f.settle()
	if status := notifications(t, f); status["authorization"] != "denied" || status["error"] != nil {
		t.Fatalf("core.notifications is %v", status)
	}
}

// tab.notify, tab.progress and tab.done refuse the forms that core.notices.add, core.notices.progress and core.notices.done refuse,
// with the same texts (docs/spec/notifications.md#plugin-notices).
func TestATabNoticeIsRefusedOutsideItsForm(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	for params, want := range map[string]string{
		`{"title":"a"}`:                                 "a notice kind must be success, info, warning, error or progress",
		`{"kind":"info","title":""}`:                    "a notice title must be 1 to 120 characters without control characters",
		`{"kind":"info","title":"a","text":"\u0007"}`:   "a notice text must be 0 to 1024 characters without control characters",
		`{"kind":"info","title":"a","policy":"system"}`: "a notice takes only kind, title, text, action and system; found policy",
	} {
		if got := failure(t, viewCall(t, f, stored, surface, "tab.notify", json.RawMessage(params))); got != want {
			t.Fatalf("%.40s is refused with %q, want %q", params, got, want)
		}
	}
	plain, _ := viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": "plain"})["result"].(string)
	if got := failure(t, viewCall(t, f, stored, surface, "tab.progress", map[string]any{"id": plain, "progress": 0.5})); got != "notice "+plain+" is not a progress notice" {
		t.Fatalf("tab.progress of a notice that is not a progress notice is refused with %q", got)
	}
}

// A progress notice of a tab takes its progress and ends as success (docs/spec/notifications.md#plugin-notices).
func TestATabProgressNoticeTakesItsProgressAndEnds(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	id, _ := viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "progress", "title": "copying"})["result"].(string)
	if reply := viewCall(t, f, stored, surface, "tab.progress", map[string]any{"id": id, "progress": 0.5}); reply["error"] != nil {
		t.Fatalf("tab.progress answered %v", reply)
	}
	if reply := viewCall(t, f, stored, surface, "tab.done", map[string]any{"id": id, "kind": "success", "title": "copied"}); reply["error"] != nil {
		t.Fatalf("tab.done answered %v", reply)
	}
	if notice := cardNotice(t, f, surface); notice == nil || notice["kind"] != "success" || notice["title"] != "copied" {
		t.Fatalf("the card reports the notice %v, want the success copied", notice)
	}
}

// core.notices.add {plugin} with system keeps its notice under the plugin while no surface of the plugin is visible: the notification
// has the plugin name as its title and the text as its body, a visible surface of the plugin removes it, and its activation selects
// no tab (docs/spec/notifications.md#plugin-notices).
func TestAPluginSystemNoticeIsPostedUnderItsPlugin(t *testing.T) {
	f, stored := surfaceShell(t)
	if err := f.finish("core.notices.add", map[string]any{"plugin": "boxprobe", "kind": "info", "title": "sync", "text": "the sync ended", "system": true}); err != nil {
		t.Fatalf("core.notices.add with plugin and system: %v", err)
	}
	posted := hostCalls(stored, "notify")
	if len(posted) != 1 || !strings.Contains(posted[0], `"surface":"boxprobe"`) || !strings.Contains(posted[0], `"title":"브라우저"`) ||
		!strings.Contains(posted[0], `"body":"the sync ended"`) {
		t.Fatalf("the host took %v", posted)
	}
	f.shell.Event("notification-activated", []any{map[string]any{"surface": "boxprobe"}})
	f.settle()
	if status := notifications(t, f); status["error"] != nil {
		t.Fatalf("the activation of a plugin notification failed: %v", status)
	}
	f.run("core.card.split", map[string]string{"card": f.tabbedCards()[0], "side": "right", "plugin": "boxprobe"})
	f.run("core.card.focus", map[string]string{"card": f.tabbedCards()[1]})
	f.settle()
	if got := hostCalls(stored, "notificationRemove"); len(got) != 1 || !strings.Contains(got[0], `"surface":"boxprobe"`) {
		t.Fatalf("the host removed %v", got)
	}
}

// page.notify gives the plugin of the view a notice with the plugin as its source and answers its id, keeps a system notice under the
// plugin while no surface of the plugin is visible, and page.progress and page.done run the progress and the end of the notice
// (docs/spec/notifications.md#plugin-notices).
func TestAPageNoticeIsANoticeOfThePluginOfItsView(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	f.run("core.card.split", map[string]string{"card": f.tabbedCards()[0], "side": "right", "plugin": "boxprobe"})
	f.run("core.card.focus", map[string]string{"card": f.tabbedCards()[1]})
	f.settle()
	reply := viewCall(t, f, stored, surface, "page.notify", map[string]any{"kind": "progress", "title": "sync", "system": true})
	id, ok := reply["result"].(string)
	if !ok || id == "" {
		t.Fatalf("the reply of page.notify is %v, want the id of the notice", reply)
	}
	if entry := entryTitled(t, f, "sync"); entry.ID != id || entry.Source["kind"] != "plugin" || entry.Source["plugin"] != "textprobe" {
		t.Fatalf("the entry is %+v, want the notice %s of the plugin textprobe", entry, id)
	}
	posted := hostCalls(stored, "notify")
	if len(posted) != 1 || !strings.Contains(posted[0], `"surface":"textprobe"`) || !strings.Contains(posted[0], `"title":"터미널"`) ||
		!strings.Contains(posted[0], `"body":"sync"`) {
		t.Fatalf("the host took %v", posted)
	}
	if reply := viewCall(t, f, stored, surface, "page.progress", map[string]any{"id": id, "progress": 0.5}); reply["error"] != nil {
		t.Fatalf("the reply of page.progress is %v", reply)
	}
	if got := entryTitled(t, f, "sync").Progress; got == nil || *got != 0.5 {
		t.Fatalf("the progress is %v, want 0.5", got)
	}
	if reply := viewCall(t, f, stored, surface, "page.done", map[string]any{"id": id, "kind": "success", "title": "synced"}); reply["error"] != nil {
		t.Fatalf("the reply of page.done is %v", reply)
	}
	if entry := entryTitled(t, f, "synced"); entry.ID != id || entry.Kind != "success" {
		t.Fatalf("the entry is %+v, want the ended notice %s as success", entry, id)
	}
}

func TestAPressOfTheHostFocusesTheCardOfItsView(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := otherCard(t, f, stored)
	f.shell.Event("surface-pressed", []any{surface})
	f.settle()
	reply := viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": "seen", "system": true})
	if reply["error"] != nil || len(hostCalls(stored, "notify")) != 0 {
		t.Fatalf("the pressed view is not the visible tab: %v %v", reply, hostCalls(stored, "notify"))
	}
}

func TestADropOnAViewBehindTheDebugViewIsRecordedAsItsReason(t *testing.T) {
	f, stored := surfaceShell(t)
	x, y := middle(stored.lastSurfaces(t)[terminalSurface(t, stored)])
	f.do("core.debug.open", nil)
	f.shell.Event("files-dropped", []any{dropText(t, x, y)})
	droppedWith(t, f, "drop: no surface is under the drop point")
}

func TestANotificationIsNamedAsItsTabIsNamed(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := otherCard(t, f, stored)
	viewCall(t, f, stored, surface, "tab.title", "builds")
	viewCall(t, f, stored, surface, "tab.modified", true)
	viewCall(t, f, stored, surface, "tab.notify", map[string]any{"kind": "info", "title": "the build ended", "system": true})
	posted := hostCalls(stored, "notify")
	if len(posted) != 1 || !strings.Contains(posted[0], `"title":"● builds"`) {
		t.Fatalf("the host took %v", posted)
	}
}

// contract: project-data.write.outran-read-keeps-the-write
func TestASnapshotThatAWriteOutranKeepsTheWrite(t *testing.T) {
	f, stored := surfaceShell(t)
	surface := terminalSurface(t, stored)
	viewCall(t, f, stored, surface, "runtime.data.on", nil)
	write := func(id int, key string, value any) {
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": id,
			"command": "runtime.data.set", "params": map[string]any{"key": key, "value": value}}})
	}
	// The store answers the first write with its event, whose read stands in the order before the second write.
	write(1, "marks", []string{"one"})
	f.shell.Event("workspace-changed", nil)
	write(2, "notes", "two")
	f.settle()
	viewCall(t, f, stored, surface, "runtime.data.set", map[string]any{"key": "marks", "value": []string{"three"}})
	if got := storedData(t, stored); !strings.Contains(got, `"notes":{"format":2,"value":"two"}`) {
		t.Fatalf("the project stores %s", got)
	}
	if got := strings.Join(dataEvents(t, stored, surface), " "); got != "marks notes marks" {
		t.Fatalf("the view heard %s", got)
	}
}

// labelled tells whether an element of nodes carries the label.
func labelled(nodes []ui.ElementNode, label string) bool {
	for _, node := range nodes {
		if node.Label == label || labelled(node.Children, label) {
			return true
		}
	}
	return false
}
