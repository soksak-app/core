package workbench_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// homeRead is the part of the status core.home that the home tests read.
type homeRead struct {
	Query         string            `json:"query"`
	Selected      *string           `json:"selected"`
	Rows          []string          `json:"rows"`
	PreviewErrors map[string]string `json:"previewErrors"`
	FolderErrors  map[string]string `json:"folderErrors"`
}

// runHome runs a command of the home and returns the error that it answered.
func runHome(t *testing.T, f *shellFixture, name string, params any) error {
	t.Helper()
	raw, err := json.Marshal(params)
	if err != nil {
		t.Fatal(err)
	}
	var failure error
	f.shell.Registry().RunLater(name, raw, func(_ any, err error) { failure = err })
	f.settle()
	return failure
}

// The rows list the pinned projects first, then the others, each group by its last-opened time (docs/spec/projects.md#project-home).
func TestTheHomeListsThePinnedProjectsFirst(t *testing.T) {
	f, _, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.settle()
	if got := status[homeRead](t, f, "core.home").Rows; len(got) != 2 {
		t.Fatalf("the rows are %q, want the two projects", got)
	}
	f.run("core.home.pin", map[string]string{"project": beta})
	if rows := status[homeRead](t, f, "core.home").Rows; rows[0] != beta {
		t.Fatalf("the pinned %s is not the first row: %q", beta, rows)
	}
}

// core.projects reports pinned false for a project without a stored pin, the form that an unpin stores, and a second pin of a project
// unpins it (docs/spec/projects.md#project-home).
func TestASecondPinUnpinsTheProject(t *testing.T) {
	f, _, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	pinned := func() any {
		for _, project := range status[[]map[string]any](t, f, "core.projects") {
			if project["id"] == beta {
				return project["pinned"]
			}
		}
		t.Fatalf("core.projects does not list %s", beta)
		return nil
	}
	if got := pinned(); got != false {
		t.Fatalf("before any pin core.projects reports pinned %v, want false", got)
	}
	f.run("core.home.pin", map[string]string{"project": beta})
	if got := pinned(); got != true {
		t.Fatalf("after the first pin core.projects reports pinned %v, want true", got)
	}
	f.run("core.home.pin", map[string]string{"project": beta})
	if got := pinned(); got != false {
		t.Fatalf("after the second pin core.projects reports pinned %v, want false", got)
	}
}

// The search matches a project by its name and by its path, and an empty query shows every row again.
func TestTheHomeSearchMatchesTheNameAndThePath(t *testing.T) {
	f, alpha, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.search", map[string]string{"query": "beta"})
	if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, []string{beta}) {
		t.Fatalf("the name search shows %q, want %s", rows, beta)
	}
	f.run("core.home.search", map[string]string{"query": "/work/alpha"})
	if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, []string{alpha}) {
		t.Fatalf("the path search shows %q, want %s", rows, alpha)
	}
	f.run("core.home.search", map[string]string{"query": ""})
	if rows := status[homeRead](t, f, "core.home").Rows; len(rows) != 2 {
		t.Fatalf("an empty query shows %q", rows)
	}
}

// ↑ and ↓ move the selection by one row and wrap at the ends of the list.
func TestTheHomeSelectionWrapsAtTheEndsOfTheList(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	read := status[homeRead](t, f, "core.home")
	if len(read.Rows) != 2 || read.Selected == nil || *read.Selected != read.Rows[0] {
		t.Fatalf("the first row %q is not selected: %v", read.Rows, read.Selected)
	}
	first, last := read.Rows[0], read.Rows[1]
	f.run("core.home.select", map[string]int{"step": 1})
	if got := *status[homeRead](t, f, "core.home").Selected; got != last {
		t.Fatalf("one step down selects %s, want %s", got, last)
	}
	f.run("core.home.select", map[string]int{"step": 1})
	if got := *status[homeRead](t, f, "core.home").Selected; got != first {
		t.Fatalf("the step past the last row selects %s, want the first %s", got, first)
	}
	f.run("core.home.select", map[string]int{"step": -1})
	if got := *status[homeRead](t, f, "core.home").Selected; got != last {
		t.Fatalf("the step above the first row selects %s, want the last %s", got, last)
	}
}

// Any step other than −1 or 1 is refused at the boundary of the command.
func TestTheHomeSelectRefusesAnotherStep(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	if err := runHome(t, f, "core.home.select", map[string]int{"step": 2}); err == nil {
		t.Fatal("the step 2 was accepted")
	}
	if got := status[homeRead](t, f, "core.home").Selected; got == nil {
		t.Fatal("the refused step cleared the selection")
	}
}

// Enter opens the selected row; with no row shown it answers an error instead of opening another project.
func TestTheHomeOpenWithoutARowAnswersAnError(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.search", map[string]string{"query": "no such project"})
	if err := runHome(t, f, "core.home.open", map[string]string{}); err == nil || err.Error() != "no project row is selected" {
		t.Fatalf("the open without a row answered %v", err)
	}
}

// The × button puts the row into the confirm state, which keeps the project until the removal is answered yes; no leaves the state.
func TestTheHomeRemovalAsksBeforeItRemovesTheRow(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	if !f.has("core.home.remove-ask", alpha) {
		t.Fatal("the × button of " + alpha + " is not drawn before the removal is asked")
	}
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	if !f.has("core.home.confirm", alpha) || f.has("core.home.remove-ask", alpha) {
		t.Fatal("the confirm state does not replace the row of " + alpha)
	}
	if rows := status[homeRead](t, f, "core.home").Rows; !slices.Contains(rows, alpha) {
		t.Fatalf("the confirm state removed %s from the rows %q", alpha, rows)
	}
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "no"})
	if f.has("core.home.confirm", alpha) || !f.has("core.home.open", alpha) {
		t.Fatal("the answer no does not restore the row of " + alpha)
	}
}

// The answer yes removes the record of the project and leaves the other projects.
func TestTheHomeYesRemovesTheRecordOfTheProject(t *testing.T) {
	f, alpha, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "yes"})
	if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, []string{beta}) {
		t.Fatalf("after the removal the rows are %q, want %s", rows, beta)
	}
}

// A query that starts with / and matches no project shows the path row; any other unmatched query shows the no-results line.
func TestTheHomeUnmatchedQueryShowsThePathRowOrTheNoResultsLine(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.search", map[string]string{"query": "/work/new"})
	if !f.has("core.home.path", "") || f.has("core.home.no-results", "") {
		t.Fatal("the path query does not show the path row")
	}
	f.run("core.home.search", map[string]string{"query": "nothing"})
	if f.has("core.home.path", "") || !f.has("core.home.no-results", "") {
		t.Fatal("the plain unmatched query does not show the no-results line")
	}
}

// The status reports the folder error of a project whose folder cannot be read, under its id.
func TestTheHomeStatusHasTheRowsAndTheirErrors(t *testing.T) {
	f, alpha, beta := twoProjects(t)
	f.run("core.projects.browse", nil)
	read := status[homeRead](t, f, "core.home")
	if !slices.Equal(read.Rows, []string{alpha, beta}) && !slices.Equal(read.Rows, []string{beta, alpha}) {
		t.Fatalf("the rows are %q", read.Rows)
	}
	if read.Selected == nil || *read.Selected != read.Rows[0] {
		t.Fatalf("the selected row is %v, want the first row", read.Selected)
	}
	if read.FolderErrors == nil || read.PreviewErrors == nil {
		t.Fatal("the status has no error maps")
	}
}

// A pin writes its member into the stored record of the project, so core.projects reports the pin once the store holds it
// (docs/spec/projects.md#project-home, F715-2).
func TestAPinIsReportedByCoreProjectsOnceTheStoreHoldsIt(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	// The pin button of the row names the project and the action that the row takes, which changes with the pin (homeRowPin).
	if label := exposedLabel(t, f, "core.home.pin", alpha); !strings.HasSuffix(label, " 위에 고정") {
		t.Fatalf("the pin button of %s is labelled %q before the pin", alpha, label)
	}
	f.run("core.home.pin", map[string]string{"project": alpha})
	f.settle()
	if label := exposedLabel(t, f, "core.home.pin", alpha); !strings.HasSuffix(label, " 고정 풀기") {
		t.Fatalf("the pin button of %s is labelled %q after the pin", alpha, label)
	}
	if pinned, _ := f.host.project(alpha)["pinned"].(bool); !pinned {
		t.Fatal("the store does not hold the pin")
	}
	for _, entry := range status[[]map[string]any](t, f, "core.projects") {
		if entry["id"] == alpha && entry["pinned"] != true {
			t.Fatalf("core.projects reports the project %v without its pin", entry)
		}
	}
}

// A failed open from the home shows its failure as a toast that the person dismisses through the error display path
// (docs/spec/projects.md#project-home, F1033-2).
func TestAFailedOpenFromTheHomeShowsADismissibleToast(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	project["settingsError"] = "the settings file is refused"
	f := newShell(t, &storedHost{projects: []map[string]any{project}})
	f.run("core.projects.browse", nil)
	const failure = "the settings file is refused"
	// The failure is recorded in the application log by design, so the steps run without settle, which refuses any record.
	f.shell.Registry().RunLater("core.home.open", []byte(`{"project":"`+project["id"].(string)+`"}`), func(_ any, err error) {
		if err != nil {
			t.Errorf("the open answered %v, want the failure shown as a toast", err)
		}
	})
	f.pending.drain(t)
	f.tester.Frame()
	if !f.tester.HasText(failure) {
		t.Fatalf("the home shows %q, not the failure", f.tester.Texts())
	}
	if errors := f.host.written("workbench.record.error"); len(errors) != 1 || !strings.Contains(fmt.Sprint(errors[0]), failure) {
		t.Fatalf("the shell recorded %v, want the failure once", errors)
	}
	press(t, f.tester, "core.notices.close", f.noticeFor(failure))
	f.pending.drain(t)
	f.tester.Frame()
	if f.tester.HasText(failure) {
		t.Fatal("the dismissed toast is still shown")
	}
}

// The removal of a home row answers through core.home.remove only after the host has removed the project
// (docs/spec/projects.md#project-home, F737).
func TestTheHomeRemovalAnswersAfterTheHostRemovesTheProject(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	answered := false
	var answer error
	f.shell.Registry().RunLater("core.home.remove", []byte(`{"project":"`+alpha+`"}`), func(_ any, err error) {
		answered, answer = true, err
	})
	if answered {
		t.Fatal("the removal answered before the host answered the removal request")
	}
	f.settle()
	if !answered || answer != nil {
		t.Fatalf("the removal answered %v (%v), want nil after the host", answered, answer)
	}
	if rows := status[homeRead](t, f, "core.home").Rows; slices.Contains(rows, alpha) {
		t.Fatalf("the rows %q still hold the removed project", rows)
	}
}

// A project that another window owns is open here too, as the home shows its Open badge (docs/spec/projects.md#project-home).
func TestAProjectOfAnotherWindowIsOpen(t *testing.T) {
	host := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "other"))}}
	host.open = []string{host.projects[0]["id"].(string)}
	f := newShell(t, host)
	f.settle()
	if !f.tester.HasText("열림") {
		t.Fatalf("the home shows %q, without the badge of the open project", f.tester.Texts())
	}
}

// A change of the store tells that another window has released its project, so the home drops its Open badge.
func TestTheOpenProjectsFollowTheStore(t *testing.T) {
	host := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "other"))}}
	host.open = []string{host.projects[0]["id"].(string)}
	f := newShell(t, host)
	f.settle()
	host.open = nil
	f.shell.Event("workspace-changed", nil)
	f.settle()
	// The status line shows the count text of the open badge, which contains the badge text, so the badge is matched as a whole label.
	for _, text := range f.tester.Texts() {
		if text == "열림" {
			t.Fatalf("the home still shows %q after the release", f.tester.Texts())
		}
	}
}

// homeOfTwoProjects returns a shell on the project home with the projects alpha and beta, of which beta is open.
func homeOfTwoProjects(t *testing.T) (f *shellFixture, alpha, beta string) {
	t.Helper()
	f, alpha, beta = twoProjects(t)
	f.run("core.projects.browse", nil)
	f.settle()
	return f, alpha, beta
}

func TestTheHomeKeepsItsSizeWhenTheFrameTextGrows(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	before, _ := f.tester.Find("새 프로젝트")
	f.run("core.text.larger", nil)
	f.tester.Frame()
	after, ok := f.tester.Find("새 프로젝트")
	if !ok || after.H != before.H {
		t.Fatalf("the text was %+v and is %+v", before, after)
	}
}

func TestACardShowsTheDayItsProjectOpened(t *testing.T) {
	f := openedShell(t)
	f.run("core.projects.browse", nil)
	f.tester.Frame()
	if !f.tester.HasText("오늘") {
		t.Fatalf("the home shows %q, without the day of a project opened now", f.tester.Texts())
	}
}

// A project that another window removed leaves the registry of this window when the store changes, and the window that showed it ends
// it and shows the project home (docs/spec/projects.md#settings).
func TestAProjectThatAnotherWindowRemovedLeavesTheWindow(t *testing.T) {
	stored := &storedHost{projects: []map[string]any{storedProject(tab("tab-aaaaaa", "notes"))}}
	f := newTabShell(t, stored)
	f.open(t)
	stored.mu.Lock()
	stored.projects = nil
	stored.mu.Unlock()
	f.shell.Event("workspace-changed", nil)
	f.settle()
	if projects := status[[]map[string]any](t, f.shellFixture, "core.projects"); len(projects) != 0 {
		t.Fatalf("the window still lists %v", projects)
	}
	if screen := status[map[string]any](t, f.shellFixture, "core.screen")["screen"]; screen != "home" {
		t.Fatalf("the window shows %v", screen)
	}
}

// A window that shows a project answers the removal that another window asks for through the host, so the removal goes on
// (docs/spec/projects.md#settings).
func TestTheWindowOfAProjectAnswersItsRemoval(t *testing.T) {
	f := openedShell(t)
	id := f.host.projects[0]["id"].(string)
	f.shell.Event("project-remove-request", []any{id})
	f.settle()
	equal(t, f.host.removalAnswers, []string{fmt.Sprintf(`{"allowed":true,"id":%q}`, id)})
}

func TestTheFolderCommandAnswersWithTheFolderOfTheHost(t *testing.T) {
	f := newShell(t, &storedHost{})
	answer, err := f.answerLater("core.folder.create", map[string]string{"parent": "/work", "name": "gamma"})
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	if want := `{"root":"/work/gamma","identity":"identity of /work/gamma"}`; string(encoded) != want {
		t.Fatalf("the answer is %s, want %s", encoded, want)
	}
	if len(f.host.projects) != 0 {
		t.Fatalf("the command made a project: %v", f.host.projects)
	}
}

func TestTheFolderCommandPassesOnTheRefusalOfTheHost(t *testing.T) {
	refused := errors.New("the folder exists")
	f := newShell(t, &storedHost{createRefused: refused})
	if _, err := f.answerLater("core.folder.create", map[string]string{"parent": "/work", "name": "gamma"}); err == nil || !strings.Contains(err.Error(), refused.Error()) {
		t.Fatalf("the command answered %v", err)
	}
}

func TestTheSearchFocusRefusesOutsideTheHome(t *testing.T) {
	f := openedShell(t)
	if _, err := f.answerLater("core.home.search.focus", nil); err == nil || err.Error() != "the project home is not shown" {
		t.Fatalf("the command answered %v", err)
	}
}

func TestTheShortcutFocusesTheSearch(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.tester.Key(ui.Cmd, ui.KeyO)
	f.settle()
	if !f.tester.Focused("프로젝트 찾기") {
		t.Fatal("the project search has no focus")
	}
}

func TestTheSearchFieldFiltersTheHome(t *testing.T) {
	f := openedShell(t)
	f.run("core.projects.browse", nil)
	f.click("core.home.search", "")
	f.tester.Type("없는 이름")
	f.settle()
	if !f.has("core.home.no-results", "") || !slices.Contains(f.tester.Texts(), "“없는 이름”와 맞는 프로젝트가 없다.") {
		t.Fatalf("no note of no results; the texts are %q", f.tester.Texts())
	}
	f.run("core.home.search", map[string]string{"query": "alpha"})
	if f.has("core.home.no-results", "") {
		t.Fatal("the note stays with a match")
	}
}

// A press on a row of the project home opens that row's project in place, not the selected row (docs/spec/projects.md#project-home).
func TestAPressOnAHomeRowOpensItsProject(t *testing.T) {
	f, alpha, beta := homeOfTwoProjects(t)
	home := status[homeRead](t, f, "core.home")
	target := beta
	if home.Selected != nil && *home.Selected == beta {
		target = alpha
	}
	press(t, f.tester, "core.home.open", target)
	f.settle()
	if got := status[map[string]any](t, f, "core.project")["id"]; got != target {
		t.Fatalf("the press on the row of %s opened %v", target, got)
	}
}

// Enter opens the selected row of the project home through its shortcut row; core.home.open answers in a later step, so the
// shortcut runs it as a command that answers later (docs/spec/projects.md#project-home).
func TestEnterOpensTheSelectedRowOfTheHome(t *testing.T) {
	f, alpha, beta := homeOfTwoProjects(t)
	home := status[homeRead](t, f, "core.home")
	if home.Selected == nil {
		t.Fatal("the home selects no row")
	}
	selected := *home.Selected
	if selected != alpha && selected != beta {
		t.Fatalf("the home selects %s, not a project of the fixture", selected)
	}
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if got := status[map[string]any](t, f, "core.project")["id"]; got != selected {
		t.Fatalf("Enter on the selected row %s opened %v", selected, got)
	}
}

// The key hint line is the last child of the launcher column, below the list, so it scrolls with the list (docs/design/settings-projects-plugins.html,
// .ln-foot inside .ln-in; docs/spec/projects.md#project-home).
func TestTheHomeKeyHintFollowsTheListWhenItScrolls(t *testing.T) {
	var projects []map[string]any
	for i := 0; i < 40; i++ {
		project := storedProject(tab("tab-aaaaaa", "notes"))
		project["id"] = fmt.Sprintf("prj-%02d", i)
		project["title"] = fmt.Sprintf("project %02d", i)
		project["root"] = fmt.Sprintf("/work/project-%02d", i)
		project["identity"] = "identity of " + project["root"].(string)
		projects = append(projects, project)
	}
	f := newShell(t, &storedHost{projects: projects})
	f.run("core.projects.browse", nil)
	f.settle()
	last := "prj-39"
	before := f.box("core.home.open", last)
	hintNode, ok := f.tester.Find("설정 · 플러그인")
	if !ok {
		t.Fatal("the key hint line is not drawn")
	}
	if hintNode.Y <= before.Y+before.H {
		t.Fatalf("the key hint line at %v is not below the last row, which ends at %v", hintNode.Y, before.Y+before.H)
	}
	hint := hintNode.Y
	first := f.box("core.home.open", "prj-00")
	f.tester.Scroll(first.X+first.W/2, first.Y+first.H/2, 0, 400)
	f.settle()
	moved := before.Y - f.box("core.home.open", last).Y
	if moved <= 0 {
		t.Fatalf("the last row stayed at %v after the scroll", before.Y)
	}
	hintNode, ok = f.tester.Find("설정 · 플러그인")
	if !ok || hint-hintNode.Y != moved {
		t.Fatalf("the key hint line moved by %v, want %v with the list", hint-hintNode.Y, moved)
	}
}

// The selected row draws its background on the line that holds the open button and both action buttons: the line spans the
// action buttons, and the open button ends before them (docs/spec/projects.md#project-home).
func TestTheSelectedRowBackgroundCoversItsActionButtons(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	tree := f.tester.ElementTree()
	open, ok := exposedNode(tree, "core.home.open", alpha)
	if !ok {
		t.Fatalf("no element core.home.open %q", alpha)
	}
	pin, ok := exposedNode(tree, "core.home.pin", alpha)
	if !ok {
		t.Fatalf("no element core.home.pin %q", alpha)
	}
	remove, ok := exposedNode(tree, "core.home.remove-ask", alpha)
	if !ok {
		t.Fatalf("no element core.home.remove-ask %q", alpha)
	}
	line, ok := parentOf(tree, pin.ID)
	if !ok {
		t.Fatalf("the pin button of %s has no parent", alpha)
	}
	if parent, _ := parentOf(tree, remove.ID); parent.ID != line.ID {
		t.Fatalf("the pin and remove buttons of %s are in different lines", alpha)
	}
	if !contains(line.Bounds, pin.Bounds) || !contains(line.Bounds, remove.Bounds) {
		t.Fatalf("the line %v of %s does not cover its action buttons %v and %v", line.Bounds, alpha, pin.Bounds, remove.Bounds)
	}
	if contains(open.Bounds, remove.Bounds) || open.Bounds.X+open.Bounds.W > pin.Bounds.X {
		t.Fatalf("the open button %v of %s overlaps its action buttons", open.Bounds, alpha)
	}
}

// parentOf returns the element whose children include the element with the ID.
func parentOf(nodes []ui.ElementNode, id uint64) (ui.ElementNode, bool) {
	for _, n := range nodes {
		for _, child := range n.Children {
			if child.ID == id {
				return n, true
			}
		}
		if p, ok := parentOf(n.Children, id); ok {
			return p, true
		}
	}
	return ui.ElementNode{}, false
}

// contains reports whether the rectangle outer holds the rectangle inner.
func contains(outer, inner ui.Rect) bool {
	return inner.X >= outer.X && inner.Y >= outer.Y && inner.X+inner.W <= outer.X+outer.W && inner.Y+inner.H <= outer.Y+outer.H
}

// exposedLabel returns the label of the element with the element name and item, as the element tree draws it.
func exposedLabel(t *testing.T, f *shellFixture, name, item string) string {
	t.Helper()
	node, ok := exposedNode(f.tester.ElementTree(), name, item)
	if !ok {
		t.Fatalf("no element %s %q", name, item)
	}
	return node.Label
}

// selectRow selects the row of the project with the selection step of core.home.select, since a row shows its pin and × buttons on
// hover or selection (docs/spec/projects.md#project-home). The first row is selected at first.
func selectRow(t *testing.T, f *shellFixture, id string) {
	t.Helper()
	rows := status[homeRead](t, f, "core.home").Rows
	if len(rows) == 2 && rows[0] != id {
		if err := runHome(t, f, "core.home.select", map[string]any{"step": 1}); err != nil {
			t.Fatal(err)
		}
	}
}

// Cmd+Backspace puts the selected row into the removal confirm state, as its × button does, also while the search field has focus: the
// design's launcher input runs it (docs/spec/projects.md#project-home).
func TestTheShortcutAsksTheRemovalOfTheSelectedRow(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	f.tester.Key(ui.Cmd, ui.KeyBackspace)
	f.settle()
	if !f.has("core.home.confirm", alpha) || f.has("core.home.remove-ask", alpha) {
		t.Fatalf("cmd+Backspace does not put the selected row %s into the confirm state", alpha)
	}
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "no"})
	f.run("core.home.search.focus", nil)
	f.tester.Key(ui.Cmd, ui.KeyBackspace)
	f.settle()
	if !f.has("core.home.confirm", alpha) {
		t.Fatal("cmd+Backspace in the search field does not ask the removal of the selected row")
	}
}

// The search field shows the shortcut of its focus command in the key text of the platform as a caption after the field
// (docs/spec/projects.md#project-home).
func TestTheSearchFieldShowsItsShortcut(t *testing.T) {
	f := newShell(t, &storedHost{})
	if key := platformKey("⌘O", "Ctrl+O"); !f.tester.HasText(key) {
		t.Fatalf("the search field shows no caption %s: %q", key, f.tester.Texts())
	}
}

// The launcher column is at most home-w wide and centred in the window, so its left edge is at least (window - home-w) / 2 in from the
// left of the window (docs/design/settings-projects-plugins.html, .ln-in: width min(660px, 100%)).
func TestTheHomeColumnIsAtMostHomeWideAndCentred(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	homeW, _ := declared.Metric("home-w")
	const windowW = 1200
	field := f.box("core.home.search", "")
	if want := (windowW - float32(homeW)) / 2; field.X < want-.5 {
		t.Fatalf("the search starts at %v, the column of %v wide centred in %v starts at %v", field.X, homeW, windowW, want)
	}
}

// The mark of a project shows the first letter of its name in capitals (docs/design/settings-projects-plugins.html, pIcon: name.slice(0, 1).toUpperCase()).
func TestTheHomeMarkShowsTheCapitalInitialOfTheName(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	for _, initial := range []string{"A", "B"} {
		if !f.tester.HasText(initial) {
			t.Fatalf("the home shows %q, without the mark %s of a project", f.tester.Texts(), initial)
		}
	}
}

// markRGB is the colour of a project mark: the hue of the id, which the hash of docs/design/settings-projects-plugins.html (pIcon) gives over the code units of
// the id, at saturation 42% and lightness 42%, converted to RGB.
func markRGB(id string) [3]float64 {
	hue := 0
	for _, r := range id {
		hue = (hue*31 + int(r)) % 360
	}
	const sat, light = 0.42, 0.42
	chroma := (1 - absFloat(2*light-1)) * sat
	hp := float64(hue) / 60
	x := chroma * (1 - absFloat(float64(int(hp)%2)+(hp-float64(int(hp)))-1))
	m := light - chroma/2
	var r, g, b float64
	switch int(hp) {
	case 0:
		r, g, b = chroma, x, 0
	case 1:
		r, g, b = x, chroma, 0
	case 2:
		r, g, b = 0, chroma, x
	case 3:
		r, g, b = 0, x, chroma
	case 4:
		r, g, b = x, 0, chroma
	default:
		r, g, b = chroma, 0, x
	}
	return [3]float64{(r + m) * 255, (g + m) * 255, (b + m) * 255}
}

func absFloat(v float64) float64 {
	if v < 0 {
		return -v
	}
	return v
}

// The mark of a project is a square of 28 points (docs/design/settings-projects-plugins.html, .p-ic) in the colour of its id. The sample lies 13 points left
// of the letter: outside a square of 24 points, inside one of 28.
func TestTheMarkIsA28PointSquareOfItsIdHue(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	for _, project := range f.host.projects {
		title, id := project["title"].(string), project["id"].(string)
		letter, ok := f.tester.Find(strings.ToUpper(title[:1]))
		if !ok {
			t.Fatalf("the home shows %q, without the mark of %s", f.tester.Texts(), title)
		}
		x, y := letter.X+letter.W/2-13, letter.Y+letter.H/2
		got := f.pixelOf(x, y)
		want := markRGB(id)
		for channel, value := range []uint8{got.R, got.G, got.B} {
			if d := float64(value) - want[channel]; d > 2 || d < -2 {
				t.Fatalf("the mark of %s at %v, %v is %v, want %v (hue of id %s)", title, x, y, got, want, id)
			}
		}
	}
}

// The corner of a mark is rounded at mark-r, 6 points, whatever the theme radius is (docs/design/settings-projects-plugins.html, .p-ic). The theme slate has
// no corner radius, so a mark that takes the theme radius has a square corner, and the sample 1 point inside both axes of the corner is
// the mark colour; a mark of 6 points rounds that corner, and the sample shows the window instead.
func TestTheMarkCornerIsRoundedAtMarkRWhateverTheTheme(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "slate", "mode": "light"})
	f.settle()
	for _, project := range f.host.projects {
		title, id := project["title"].(string), project["id"].(string)
		letter, ok := f.tester.Find(strings.ToUpper(title[:1]))
		if !ok {
			t.Fatalf("the home shows %q, without the mark of %s", f.tester.Texts(), title)
		}
		left, top := letter.X+letter.W/2-14, letter.Y+letter.H/2-14
		got := f.pixelOf(left+1, top+1)
		want := markRGB(id)
		square := true
		for channel, value := range []uint8{got.R, got.G, got.B} {
			if d := float64(value) - want[channel]; d > 2 || d < -2 {
				square = false
			}
		}
		if square {
			t.Fatalf("the corner of the mark of %s is %v, the mark colour %v: the corner is square, not rounded at mark-r", title, got, want)
		}
	}
}

// homeLogo returns the first logo image below the title bar, which is the logo of the project home.
func homeLogo(f *shellFixture, below float32) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Role == ui.RoleImage && node.Bounds.Y >= below && !ok {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// homeBrand returns the brand button under the title bar, which the project home must not have.
func homeBrand(f *shellFixture, below float32) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Label == "soksak" && node.Role == ui.RoleButton && node.Bounds.Y >= below && !ok {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// The project home starts 48 points below the title bar and has 24 points on each side (docs/design/settings-projects-plugins.html, .ln-in: padding 48px 24px
// 28px). The brand of the home is the first element of the column.
func TestTheHomeStartsFortyEightPointsBelowTheTitleBar(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	bar := f.box("core.chrome.bar", "")
	logo, ok := homeLogo(f, bar.Y+bar.H)
	if !ok {
		t.Fatalf("the home shows no logo below the title bar %+v", bar)
	}
	if got := logo.Bounds.Y - (bar.Y + bar.H); got < 47.5 || got > 48.5 {
		t.Fatalf("the home logo starts %v below the title bar, want 48", got)
	}
}

// The project home shows its logo without a press: the brand button of the title bar is the only control named soksak, since an element
// name stands for one element (docs/spec/exposure.md#entry-fields) and the logo of the home is not a control (docs/design/settings-projects-plugins.html, .ln-brand).
func TestTheHomeLogoIsNotASecondBrandControl(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	bar := f.box("core.chrome.bar", "")
	if brand, ok := homeBrand(f, bar.Y+bar.H); ok {
		t.Fatalf("the home shows a second brand control %q at %+v below the title bar", brand.Label, brand.Bounds)
	}
}

// The project list of the home is one list, as wide as the home column and centred in the window (docs/design/settings-projects-plugins.html, .ln-list in
// .ln-in, which is min(660px, 100%) wide). Its role is a list named by its declared label, as the design's listbox is.
func TestTheHomeListIsOneListAsWideAsTheColumnAndCentred(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	homeW, _ := declared.Metric("home-w")
	const windowW = 1200
	var list ui.ElementNode
	found := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Role == ui.RoleListBox && node.Label == "프로젝트" && !found {
				list, found = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	if !found {
		t.Fatalf("the home has no list named 프로젝트")
	}
	if want := (windowW - float32(homeW)) / 2; list.Bounds.X < want-.5 || list.Bounds.X > want+.5 || list.Bounds.W < float32(homeW)-.5 || list.Bounds.W > float32(homeW)+.5 {
		t.Fatalf("the list is %+v, want %v wide at %v in %v", list.Bounds, homeW, (windowW-float32(homeW))/2, windowW)
	}
}

// The project home brand is the soksak logo of the title bar, its icon tile and its wordmark, with no name beside it
// (docs/spec/projects.md#project-home).
func TestTheHomeBrandIsTheSoksakLogoWithNoNameBesideIt(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	if _, ok := f.tester.Find("SOKSAK"); ok {
		t.Fatalf("the home brand shows the name SOKSAK beside the logo; the texts are %q", f.tester.Texts())
	}
	bar := f.box("core.chrome.bar", "")
	logo, ok := homeLogo(f, bar.Y+bar.H)
	if !ok {
		t.Fatalf("the home shows no logo below the title bar %+v", bar)
	}
	// The brand logo box is 323 by 80, the icon tile and the wordmark.
	if want := logo.Bounds.H * 323 / 80; logo.Bounds.W < want-.5 || logo.Bounds.W > want+.5 {
		t.Fatalf("the home logo is %v wide at %v high, want the brand logo %v wide", logo.Bounds.W, logo.Bounds.H, want)
	}
}

// The logo of the project home is 22 points high (docs/design/settings-projects-plugins.html, .ln-brand .ico svg 22px).
func TestTheHomeLogoIsTwentyTwoPointsHigh(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	bar := f.box("core.chrome.bar", "")
	logo, ok := homeLogo(f, bar.Y+bar.H)
	if !ok {
		t.Fatalf("the home shows no logo below the title bar %+v", bar)
	}
	if logo.Bounds.H < 21.5 || logo.Bounds.H > 22.5 {
		t.Fatalf("the home logo is %v high, want 22", logo.Bounds.H)
	}
}

// The search field starts below the brand by the column gap plus the brand's bottom margin: the design's .ln-brand has a margin of
// home-brand-below under the brand, and the launcher column has a gap of u-6 (docs/design/settings-projects-plugins.html, .ln-brand and .ln-in).
func TestTheHomeSearchStartsBelowTheBrandByTheGapAndTheBrandMargin(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	gap, _ := declared.Metric("u-6")
	below, _ := declared.Metric("home-brand-below")
	bar := f.box("core.chrome.bar", "")
	logo, ok := homeLogo(f, bar.Y+bar.H)
	if !ok {
		t.Fatalf("the home shows no logo below the title bar %+v", bar)
	}
	tagline, ok := f.tester.Find("어디서 시작할까?")
	if !ok {
		t.Fatalf("the home shows no line 어디서 시작할까?")
	}
	search, ok := f.tester.Find("프로젝트 찾기")
	if !ok {
		t.Fatalf("the home shows no search field")
	}
	brandBottom := max(logo.Bounds.Y+logo.Bounds.H, tagline.Y+tagline.H)
	if got, want := search.Y-brandBottom, float32(gap+below); got < want-.5 || got > want+.5 {
		t.Fatalf("the search starts %v below the brand, want %v (gap %v and brand margin %v)", got, want, gap, below)
	}
}

// The removal confirmation row draws the error tint of the web row: the error color at the mix weight home-confirm-mix (8%) over the card
// surface that the row sits on, as home.css does (docs/spec/projects.md#project-home).
func TestTheRemovalConfirmationRowDrawsTheErrorTint(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	tree := f.tester.ElementTree()
	cancel, ok := exposedNode(tree, "core.home.confirm", alpha)
	if !ok {
		t.Fatalf("no element core.home.confirm %q", alpha)
	}
	row, ok := parentOf(tree, cancel.ID)
	if !ok {
		t.Fatalf("the cancel button of %s has no confirmation row", alpha)
	}
	palette := f.palette()
	const share = 0.08
	blend := func(base, tint uint8) float64 {
		return float64(base)*(1-share) + float64(tint)*share
	}
	expected := [3]float64{
		blend(palette.Card.R, palette.No.R),
		blend(palette.Card.G, palette.No.G),
		blend(palette.Card.B, palette.No.B),
	}
	// The tint covers part of the row, so the test looks for a pixel of the row with the tinted color.
	tinted := 0
	for y := row.Bounds.Y; y < row.Bounds.Y+row.Bounds.H; y++ {
		for x := row.Bounds.X; x < row.Bounds.X+row.Bounds.W; x++ {
			p := f.pixelOf(x, y)
			if math.Abs(float64(p.R)-expected[0]) <= 2 && math.Abs(float64(p.G)-expected[1]) <= 2 && math.Abs(float64(p.B)-expected[2]) <= 2 {
				tinted++
			}
		}
	}
	if tinted == 0 {
		t.Fatalf("no pixel of the confirmation row %v has the error color at 8%% over the card %v, want about %.1f %.1f %.1f", row.Bounds, palette.Card, expected[0], expected[1], expected[2])
	}
}

// A row whose folder the host cannot read is marked Folder cannot be opened under its path, and a row whose stored layout fails is marked
// Layout cannot be opened and shows the error of the layout once at the place home layout <root>; the reasons go through the error
// display and not onto the row (docs/spec/projects.md#persistence).
func TestARowOfAnUnreadableFolderOrLayoutIsMarkedAndShowsItsErrorOnce(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	project["spaces"].([]map[string]any)[0]["layout"].(map[string]any)["edgeWidth"] = 200
	f := startedShell(t, &storedHost{projects: []map[string]any{project},
		failing: map[string]error{"projectFolder": fmt.Errorf("project directory does not exist: /a")}})
	// The steps run without settle, which fails on each error record that the test did not declare before.
	for range 2 {
		f.pending.drain(t)
		f.tester.Frame()
	}
	for _, text := range []string{"/a", "폴더를 열 수 없음", "레이아웃을 열 수 없음"} {
		if !f.tester.HasText(text) {
			t.Fatalf("the row does not show %q: %q", text, f.tester.Texts())
		}
	}
	read := status[homeRead](t, f, "core.home")
	if read.PreviewErrors["prj-a"] == "" || read.FolderErrors["prj-a"] == "" {
		t.Fatalf("the status reports %v and %v", read.PreviewErrors, read.FolderErrors)
	}
	var layouts []string
	for _, record := range f.shownRecords() {
		if record.where == "home layout /a" {
			layouts = append(layouts, record.text)
		}
	}
	if len(layouts) != 1 || layouts[0] != read.PreviewErrors["prj-a"] {
		t.Fatalf("the layout errors shown are %q, want one %q", layouts, read.PreviewErrors["prj-a"])
	}
}
