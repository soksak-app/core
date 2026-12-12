// The tabs of the projects: one for each project of the workspace, ordered by a drag, in the first row or in the column of the left mode.
package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// fixtureHeight is the height of the window of the fixture.
const fixtureHeight float32 = 800

// twoProjects opens two projects and returns their ids, the shown one last.
func twoProjects(t *testing.T) (*shellFixture, string, string) {
	t.Helper()
	f := openedShell(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectOpening": "tabs"}, "scope": "common"})
	f.run("core.home.open-path", map[string]string{"path": "/work/beta"})
	f.settle()
	return f, f.host.projects[0]["id"].(string), f.host.projects[1]["id"].(string)
}

func TestEveryProjectHasATab(t *testing.T) {
	f, first, second := twoProjects(t)
	if !f.has("core.project-tab", first) || !f.has("core.project-tab", second) {
		t.Fatalf("the tabs of %s and %s are not both drawn", first, second)
	}
	f.click("core.project-tab", first)
	if got := status[struct{ ID string }](t, f, "core.project"); got.ID != first {
		t.Fatalf("the tab shows %s, not %s", got.ID, first)
	}
}

func dragBetween(f *shellFixture, from, to ui.Rect) {
	x, y := from.X+from.W/2, from.Y+from.H/2
	f.tester.Move(x, y)
	f.tester.Press(x, y)
	f.tester.Frame()
	endX, endY := to.X+to.W/2, to.Y+to.H/2
	for i := float32(1); i <= 4; i++ {
		f.tester.Move(x+(endX-x)*i/4, y+(endY-y)*i/4)
		f.tester.Frame()
	}
	f.tester.Release(endX, endY)
	f.settle()
}

func TestADragOrdersTheProjectTabs(t *testing.T) {
	f, first, second := twoProjects(t)
	dragBetween(f, f.box("core.project-tab", second), f.box("core.project-tab", first))
	if f.host.projects[0]["id"] != second || f.host.projects[1]["id"] != first {
		t.Fatalf("the store holds %v then %v", f.host.projects[0]["id"], f.host.projects[1]["id"])
	}
	if f.box("core.project-tab", second).X >= f.box("core.project-tab", first).X {
		t.Fatal("the tabs did not change places")
	}
}

func TestTheLeftColumnHoldsTheProjectTabs(t *testing.T) {
	f, first, second := twoProjects(t)
	if f.has("core.projects.column", "") {
		t.Fatal("a column in the top mode")
	}
	top := f.box("core.card", f.cardsOf()[0]["card"].(string))
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectTabs": "left"}})
	f.settle()
	column := f.box("core.projects.column", "")
	if column.X != 0 || column.W != 64 {
		t.Fatalf("the column is at %+v", column)
	}
	// The column runs to the status bar, which stands under the work area (docs/spec/external-sidebars.md#status-bar).
	if want := fixtureHeight - statusBarHeight(t); column.Y+column.H != want {
		t.Fatalf("the column ends at %v, not at the status bar %v", column.Y+column.H, want)
	}
	for _, id := range []string{first, second} {
		tab := f.box("core.project-tab", id)
		if tab.X < column.X || tab.X+tab.W > column.X+column.W || tab.H != 36 {
			t.Fatalf("the tab %s is at %+v in the column %+v", id, tab, column)
		}
	}
	add := f.box("core.project-tab.add", "")
	if add.H != 24 || add.X < column.X || add.X+add.W > column.X+column.W {
		t.Fatalf("the add button is at %+v", add)
	}
	card := f.box("core.card", f.cardsOf()[0]["card"].(string))
	if card.X != top.X+column.W || card.Y != top.Y {
		t.Fatalf("the card is at %+v, and at %+v before", card, top)
	}
	space := f.box("core.space-tab", "")
	if space.X < column.X+column.W {
		t.Fatalf("the space tab is at %+v, under the column %+v", space, column)
	}
	f.run("core.projects.browse", nil)
	if f.has("core.projects.column", "") {
		t.Fatal("a column in the project home")
	}
}

func TestARenameFitsTheColumn(t *testing.T) {
	f, first, _ := twoProjects(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectTabs": "left"}})
	f.settle()
	f.run("core.rename.begin", map[string]string{"kind": "project", "id": first})
	column, field := f.box("core.projects.column", ""), f.box("core.rename.input", "")
	if field.X < column.X || field.X+field.W > column.X+column.W {
		t.Fatalf("the field %+v leaves the column %+v", field, column)
	}
}

func TestADragOrdersTheTabsOfTheColumn(t *testing.T) {
	f, first, second := twoProjects(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectTabs": "left"}})
	f.settle()
	dragBetween(f, f.box("core.project-tab", second), f.box("core.project-tab", first))
	if f.host.projects[0]["id"] != second {
		t.Fatalf("the store holds %v first", f.host.projects[0]["id"])
	}
	if f.box("core.project-tab", second).Y >= f.box("core.project-tab", first).Y {
		t.Fatal("the tabs did not change places")
	}
}

// In the column the close button shows only on the tab under the pointer or with the focus.
func TestTheFocusShowsTheCloseButtonOfTheColumn(t *testing.T) {
	f, first, _ := twoProjects(t)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"projectTabs": "left"}})
	f.settle()
	f.tester.Move(600, 400)
	f.tester.Frame()
	mark, tab := f.box("core.project-tab.close", first), f.box("core.project-tab", first)
	// The points of the box of the button that differ from the chip, which the glyph ✕ draws; its middle point can fall between its strokes.
	drawn := func() int {
		chip, count := f.pixelOf(tab.X+2, tab.Y+tab.H/2), 0
		for y := mark.Y; y < mark.Y+mark.H; y++ {
			for x := mark.X; x < mark.X+mark.W; x++ {
				if f.pixelOf(x, y) != chip {
					count++
				}
			}
		}
		return count
	}
	if hidden := drawn(); hidden != 0 {
		t.Fatalf("the close button draws %d points while the pointer is off its tab and the tab has no focus", hidden)
	}
	f.run("core.focus.set", map[string]any{"name": "core.project-tab.close", "index": 0})
	f.tester.Key(0, ui.KeyTab)
	f.tester.Key(ui.Shift, ui.KeyTab)
	f.settle()
	if drawn() == 0 {
		t.Fatal("the focus did not show the close button")
	}
}

// The add button of the project tabs in the chrome row is a .bar-tab of the chip height project-chip-h, as the project tabs beside it, and
// the add button of the space tabs has the space tab height space-tab-h (packages/workbench/app.css, .bar-tab and .tabs--space .bar-tab).
func TestTheAddButtonOfTheProjectTabsHasTheChipHeight(t *testing.T) {
	f, first, _ := twoProjects(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	chip, space := float32(declared.ChromeNumber("project-chip-h", "px")), float32(declared.ChromeNumber("space-tab-h", "px"))
	if add, tab := f.box("core.project-tab.add", ""), f.box("core.project-tab", first); add.H != chip || tab.H != chip {
		t.Fatalf("the add button of the project tabs is at %+v beside the tab %+v, want the chip height %v", add, tab, chip)
	}
	if spaceAdd := f.box("core.space-tab.add", ""); spaceAdd.H != space {
		t.Fatalf("the add button of the space tabs is %v high, want %v", spaceAdd.H, space)
	}
}

// The title bar logo and the home entry of the status bar show the project home while the settings tab is in front, as a press on a
// project tab shows the work screen: the settings tab stays open behind the home (docs/spec/settings.md#opening-and-closing).
func TestTheProjectHomeComesToTheFrontOfTheSettingsTab(t *testing.T) {
	for _, command := range []string{"core.projects.browse", "core.home.show"} {
		t.Run(command, func(t *testing.T) {
			f, _, _ := twoProjects(t)
			f.run("core.settings.open", nil)
			f.settle()
			f.run(command, nil)
			f.settle()
			if screen := status[map[string]any](t, f, "core.screen")["screen"]; screen != "home" {
				t.Fatalf("%s with the settings tab in front shows the screen %v, want home", command, screen)
			}
			if tab := status[map[string]any](t, f, "core.settings-tab"); tab == nil {
				t.Fatalf("%s closed the settings tab, want it open behind the home", command)
			}
		})
	}
}
