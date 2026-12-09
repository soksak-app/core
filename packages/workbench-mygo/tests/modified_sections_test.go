// The questions about modified section surfaces before an operation that ends them (docs/spec/plugins.md#tab-reports): a window operation
// asks about the tabs of the shown space and then about its section surfaces, each at its section in its sidebar, which the window shows
// first; core.card.close asks after the tabs of the card about the section surfaces of its card sidebars.
package workbench_test

import (
	"encoding/json"
	"errors"
	"reflect"
	"slices"
	"strings"
	"testing"
	"unicode/utf16"
)

// sectionsSaved is sidebarsInstalled with fieldprobe declaring the save command fieldprobe.save.
var sectionsSaved = strings.Replace(sidebarsInstalled, `"description":"fieldprobe",`,
	`"description":"fieldprobe","surface":{"composition":{"kind":"view","page":"ui/index.html"},"save":"fieldprobe.save"},`+
		`"exposes":{"commands":[{"name":"fieldprobe.save","description":"saves","params":{"type":"object","properties":{}},"result":{"type":"null"}}]},`, 1)

// surfaceCalled delivers a call of the view of the surface of plugin.
func (f *shellFixture) surfaceCalled(surface, plugin, command string, params any) {
	f.t.Helper()
	f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": command, "params": params}})
	f.settle()
}

// runAnswered runs the command name with params as the endpoint runs it and returns where its answer goes.
func (f *shellFixture) runAnswered(name string, params any) *commandAnswer {
	f.t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		f.t.Fatal(err)
	}
	answer := &commandAnswer{}
	f.shell.Registry().RunLater(name, raw, func(value any, err error) { answer.value, answer.err, answer.done = value, err, true })
	f.settle()
	return answer
}

// commandAnswer is the answer of a command that runs later.
type commandAnswer struct {
	value any
	err   error
	done  bool
}

// A project close asks about the modified tab first, then about the modified section surface of the left window sidebar, whose switch
// is off: the window shows the sidebar, asks at the section and keeps the sidebar shown after the answer. The plugin of the section
// declares no surface.save, so 저장하고 닫기 is absent.
func TestAProjectCloseAsksAboutASectionOfAHiddenWindowSidebarAfterTheTabs(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	tree := f.sectionOf("left", "fieldprobe.tree").SurfaceID
	tab := f.tabsOf("boxprobe")[0].(map[string]any)["id"].(string)
	f.surfaceCalled(tab, "boxprobe", "tab.modified", true)
	f.surfaceCalled(tree, "fieldprobe", "tab.modified", true)
	f.click("core.chrome.left", "")
	if f.has("core.sidebar.head", "left") {
		t.Fatal("the left sidebar stands with its switch off")
	}
	project := status[map[string]any](t, f, "core.project")["id"].(string)
	answer := f.runAnswered("core.project.close", map[string]string{"id": project})
	if menu := f.menu(); !menu.Open || !strings.HasSuffix(menu.Title, " 탭에 저장하지 않은 변경이 있습니다") {
		t.Fatalf("the first question is %+v", menu)
	}
	f.click("core.picker.item", "discard")
	f.settle()
	menu := f.menu()
	if !menu.Open || menu.Title != "파일 트리 섹션에 저장하지 않은 변경이 있습니다" {
		t.Fatalf("after the tab the window asks %+v, want the question about the section %s", menu, tree)
	}
	if keys := menu.keys(); !slices.Equal(keys, []string{"discard", "keep"}) {
		t.Fatalf("the question about the section offers %q", keys)
	}
	if !f.has("core.sidebar.head", "left") || !f.has("core.sidebar.section", "left/fieldprobe.tree") {
		t.Fatal("the window asks about the section without showing its sidebar")
	}
	f.click("core.picker.item", "keep")
	if !answer.done || answer.err != nil || !reflect.DeepEqual(answer.value, map[string]bool{"closed": false}) {
		t.Fatalf("the close answered %v: %v, %v", answer.done, answer.value, answer.err)
	}
	if len(f.host.projects) != 1 {
		t.Fatalf("the host stores %v", f.host.projects)
	}
	if !f.has("core.sidebar.head", "left") {
		t.Fatal("the sidebar of the section hid again after the answer")
	}
}

// 저장하고 닫기 of a section runs the save command of its plugin on the section surface; a save that answers and leaves the section
// modified shows `저장하지 못했습니다 · <command> left the section modified` as an error notice of its sidebar, which writes its error line
// with the sidebar as its place, and keeps the section, so the operation ends.
func TestASaveThatLeavesTheSectionModifiedShowsItsErrorAndKeepsIt(t *testing.T) {
	f, stored := surfaceShellOf(t, sectionsSaved)
	tree := f.sectionOf("left", "fieldprobe.tree").SurfaceID
	f.surfaceCalled(tree, "fieldprobe", "runtime.command.register", map[string]any{"name": "fieldprobe.save"})
	f.surfaceCalled(tree, "fieldprobe", "tab.modified", true)
	project := status[map[string]any](t, f, "core.project")["id"].(string)
	answer := f.runAnswered("core.project.close", map[string]string{"id": project})
	menu := f.menu()
	if !menu.Open || menu.Title != "파일 트리 섹션에 저장하지 않은 변경이 있습니다" || !slices.Equal(menu.keys(), []string{"save", "discard", "keep"}) {
		t.Fatalf("the question is %+v", menu)
	}
	refusal := "저장하지 못했습니다 · fieldprobe.save left the section modified"
	f.declared = append(f.declared, shownRecord{"sidebar left", refusal})
	forwarded := len(stored.forwards)
	f.click("core.picker.item", "save")
	f.settle()
	forwards := stored.forwards[forwarded:]
	if len(forwards) != 1 || forwards[0]["surface"] != tree {
		t.Fatalf("the host forwarded %v, want the save to the section %s", forwards, tree)
	}
	if params, _ := forwards[0]["params"].(map[string]any); params["name"] != "fieldprobe.save" {
		t.Fatalf("the host forwarded %v", forwards)
	}
	if shown := f.shownRecords(); !slices.Contains(shown, shownRecord{"sidebar left", refusal}) {
		t.Fatalf("the shell recorded %q, want %q", shown, refusal)
	}
	if !answer.done || answer.err != nil || !reflect.DeepEqual(answer.value, map[string]bool{"closed": false}) {
		t.Fatalf("the close answered %v: %v, %v", answer.done, answer.value, answer.err)
	}
	if len(f.host.projects) != 1 {
		t.Fatalf("the host stores %v", f.host.projects)
	}
}

// core.card.close asks about the modified section surfaces of the folded card sidebar in the order of its set: the window opens the side,
// selects each section in the tabs set, and a discarded section is not asked about again before the card closes.
func TestACardCloseAsksAboutTheSectionsOfItsFoldedSidebar(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.card.sidebar.set", map[string]string{"card": "boxprobe", "side": "left", "set": "set-page"})
	dom := f.sectionOf("boxprobe:left", "boxprobe.dom").SurfaceID
	network := f.sectionOf("boxprobe:left", "boxprobe.network").SurfaceID
	f.surfaceCalled(network, "boxprobe", "tab.modified", true)
	f.surfaceCalled(dom, "boxprobe", "tab.modified", true)
	f.run("core.card.sidebar.toggle", map[string]string{"card": "boxprobe", "side": "left"})
	if f.has("core.sidebar.section", "boxprobe:left/boxprobe.dom") {
		t.Fatal("the folded side shows its section")
	}
	f.runAnswered("core.card.close", map[string]string{"card": "boxprobe"})
	f.settle()
	if menu := f.menu(); !menu.Open || menu.Title != "DOM 섹션에 저장하지 않은 변경이 있습니다" {
		t.Fatalf("the first question is %+v, want the section %s", menu, dom)
	}
	if !f.has("core.sidebar.section", "boxprobe:left/boxprobe.dom") {
		t.Fatal("the window asks about the section without opening the folded side")
	}
	f.click("core.picker.item", "discard")
	f.settle()
	if menu := f.menu(); !menu.Open || menu.Title != "네트워크 섹션에 저장하지 않은 변경이 있습니다" {
		t.Fatalf("the next question is %+v, want the section %s", menu, network)
	}
	if !f.has("core.sidebar.section", "boxprobe:left/boxprobe.network") {
		t.Fatal("the window asks about the section without selecting it in the tabs set")
	}
	f.click("core.picker.item", "discard")
	f.settle()
	if menu := f.menu(); menu.Open {
		t.Fatalf("the close asks again %+v", menu)
	}
	if slices.Contains(f.tabbedCards(), "boxprobe") {
		t.Fatal("the card stays after both sections were discarded")
	}
}

// A save of a section that the surface refuses with a cause longer than the tab error limit shows the operation and a cut cause in the
// error notice of the sidebar, and its error line holds the full cause after the shown text, as for a tab (docs/spec/plugins.md#tab-reports).
func TestASectionSaveRefusedWithALongCauseWritesTheFullCause(t *testing.T) {
	f, stored := surfaceShellOf(t, sectionsSaved)
	tree := f.sectionOf("left", "fieldprobe.tree").SurfaceID
	f.surfaceCalled(tree, "fieldprobe", "runtime.command.register", map[string]any{"name": "fieldprobe.save"})
	f.surfaceCalled(tree, "fieldprobe", "tab.modified", true)
	project := status[map[string]any](t, f, "core.project")["id"].(string)
	f.runAnswered("core.project.close", map[string]string{"id": project})
	stored.failForwards = errors.New("write refused " + strings.Repeat("x", 1100))
	item, ok := exposedNode(f.tester.ElementTree(), "core.picker.item", "save")
	if !ok {
		t.Fatalf("no save item in the question %+v", f.menu())
	}
	f.tester.ClickAt(item.Bounds.X+4, item.Bounds.Y+4)
	f.pending.drain(t)
	f.tester.Frame()
	shown := f.shownRecords()
	var text string
	for _, record := range shown {
		if record.where == "sidebar left" {
			text = record.text
		}
	}
	if !strings.HasPrefix(text, "저장하지 못했습니다 · fieldprobe.save: write refused ") {
		t.Fatalf("the shell recorded %q", shown)
	}
	shownText, full, cut := strings.Cut(text, "; full cause: ")
	if !cut || !strings.HasSuffix(full, strings.Repeat("x", 1100)) {
		t.Fatalf("the error line of the sidebar notice does not hold the full cause: %q", text)
	}
	if n := len(utf16.Encode([]rune(shownText))); n > 1024 {
		t.Fatalf("the shown error has %d characters, which is over the limit of 1024", n)
	}
}

// A modified section surface shows the dot of a modified tab before the name of its section, in the caption of a list set and in the
// tab of a tabs set, and loses it when the surface reports that it holds no changes (docs/spec/plugins.md#tab-reports).
func TestAModifiedSectionShowsTheDotBeforeItsName(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.card.sidebar.set", map[string]string{"card": "boxprobe", "side": "left", "set": "set-page"})
	tree := f.sectionOf("left", "fieldprobe.tree").SurfaceID
	network := f.sectionOf("boxprobe:left", "boxprobe.network").SurfaceID
	if f.tester.HasText("● 파일 트리") || f.tester.HasText("● 네트워크") || !f.tester.HasText("파일 트리") || !f.tester.HasText("네트워크") {
		t.Fatalf("before a change the window shows %q", f.tester.Texts())
	}
	f.surfaceCalled(tree, "fieldprobe", "tab.modified", true)
	f.surfaceCalled(network, "boxprobe", "tab.modified", true)
	if !f.tester.HasText("● 파일 트리") || !f.tester.HasText("● 네트워크") {
		t.Fatalf("the modified sections show %q, want the dot before the caption 파일 트리 and the tab 네트워크", f.tester.Texts())
	}
	f.surfaceCalled(tree, "fieldprobe", "tab.modified", false)
	if f.tester.HasText("● 파일 트리") || !f.tester.HasText("파일 트리") || !f.tester.HasText("● 네트워크") {
		t.Fatalf("after the caption section reported no changes the window shows %q", f.tester.Texts())
	}
}
