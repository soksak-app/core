package workbench_test

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"
)

// openingShell is a shell that shows the project alpha, with the opening mode mode.
func openingShell(t *testing.T, mode string) *shellFixture {
	t.Helper()
	f := newShell(t, &storedHost{common: map[string]any{"projectOpening": mode}})
	f.openFolder("/work/alpha")
	return f
}

// openFolder opens the folder root as a project.
func (f *shellFixture) openFolder(root string) {
	f.t.Helper()
	if err := f.finish("core.project.open", map[string]string{"root": root}); err != nil {
		f.t.Fatal(err)
	}
}

// projectOf returns the identifier of the project at the folder root.
func (f *shellFixture) projectOf(root string) string {
	f.t.Helper()
	for _, project := range f.host.projects {
		if project["root"] == root {
			return project["id"].(string)
		}
	}
	f.t.Fatalf("no project at %s", root)
	return ""
}

func (f *shellFixture) lastOpen() projectOpenRequest {
	f.t.Helper()
	if len(f.host.opens) == 0 {
		f.t.Fatal("no project was opened")
	}
	return f.host.opens[len(f.host.opens)-1]
}

// The first project of a window opens in place in both modes, and the mode decides the window of the second.
func TestTheOpeningModeDecidesTheWindowOfASecondProject(t *testing.T) {
	for _, mode := range []struct {
		value    string
		separate bool
		windows  int
		shown    string
	}{
		{"windows", true, 1, "/work/alpha"},
		{"tabs", false, 0, "/work/beta"},
	} {
		t.Run(mode.value, func(t *testing.T) {
			f := openingShell(t, mode.value)
			alpha := f.projectOf("/work/alpha")
			if got := f.lastOpen(); got.ID != alpha || got.Separate != mode.separate {
				t.Fatalf("the first open is %+v", got)
			}
			if f.host.windows != 0 || f.host.located != alpha {
				t.Fatalf("after the first open there are %d more windows and the window shows %s", f.host.windows, f.host.located)
			}
			f.openFolder("/work/beta")
			beta := f.projectOf("/work/beta")
			if got := f.lastOpen(); got.ID != beta || got.Separate != mode.separate {
				t.Fatalf("the second open is %+v", got)
			}
			if f.host.windows != mode.windows {
				t.Fatalf("the second open made %d windows, want %d", f.host.windows, mode.windows)
			}
			if want := f.projectOf(mode.shown); f.host.located != want {
				t.Fatalf("the window shows %s, want %s", f.host.located, want)
			}
			if f.host.project(beta)["lastOpened"] == nil {
				t.Fatal("the second project keeps no time of its opening")
			}
		})
	}
}

// A project with a window makes no other: selecting it reuses the window that it has, and the window of the request keeps its project.
func TestReopeningAProjectReusesItsWindow(t *testing.T) {
	f := openingShell(t, "windows")
	f.openFolder("/work/beta")
	alpha, beta := f.projectOf("/work/alpha"), f.projectOf("/work/beta")
	f.run("core.project.activate", map[string]string{"id": beta})
	if f.host.windows != 1 || f.host.located != alpha {
		t.Fatalf("there are %d more windows and the window shows %s", f.host.windows, f.host.located)
	}
	f.run("core.project.activate", map[string]string{"id": alpha})
	if f.host.windows != 1 || f.host.located != alpha {
		t.Fatalf("there are %d more windows and the window shows %s", f.host.windows, f.host.located)
	}
}

// A project that opens in another window takes this window from the project home back to its own project, as the page does.

// Closing the shown project moves to a project of this window and leaves the project that another window shows.
func TestClosingTheShownProjectLeavesAProjectOfAnotherWindow(t *testing.T) {
	f := openingShell(t, "windows")
	f.openFolder("/work/beta")
	opens := len(f.host.opens)
	f.run("core.project.close", map[string]string{"id": f.projectOf("/work/alpha")})
	if len(f.host.opens) != opens || f.host.located != "" {
		t.Fatalf("the window opened %v and shows %q", f.host.opens[opens:], f.host.located)
	}
}

var (
	someGeometry  = map[string]any{"x": float64(10), "y": float64(20), "width": float64(800), "height": float64(600)}
	otherGeometry = map[string]any{"x": float64(30), "y": float64(40), "width": float64(900), "height": float64(700)}
)

func wantGeometry(t *testing.T, f *shellFixture, id string, want any) {
	t.Helper()
	got, wanted := mustJSON(t, f.host.project(id)["geometry"]), mustJSON(t, want)
	if got != wanted {
		t.Fatalf("the project %s stores the geometry %s, want %s", id, got, wanted)
	}
}

func mustJSON(t *testing.T, value any) string {
	t.Helper()
	text, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}

// Leaving a project stores the geometry of its window, the next open of the project carries it, and an unchanged geometry stores nothing.
func TestAProjectKeepsTheGeometryOfItsWindow(t *testing.T) {
	f := openingShell(t, "tabs")
	f.openFolder("/work/beta")
	alpha, beta := f.projectOf("/work/alpha"), f.projectOf("/work/beta")
	if got := f.lastOpen().Geometry; string(got) != "null" {
		t.Fatalf("a project without a stored geometry opens with %s", got)
	}
	f.host.geometry = someGeometry
	f.run("core.project.activate", map[string]string{"id": alpha})
	wantGeometry(t, f, beta, someGeometry)
	f.run("core.project.activate", map[string]string{"id": beta})
	wantGeometry(t, f, alpha, someGeometry)
	if got, want := string(f.lastOpen().Geometry), mustJSON(t, someGeometry); got != want {
		t.Fatalf("the project opens with %s, want %s", got, want)
	}
	delete(f.host.project(beta), "geometry")
	f.run("core.project.activate", map[string]string{"id": alpha})
	wantGeometry(t, f, beta, nil)
	f.host.geometry = otherGeometry
	f.run("core.project.activate", map[string]string{"id": beta})
	wantGeometry(t, f, alpha, otherGeometry)
}

// The project home and a window without an ordinary size store nothing.
func TestAGeometryWithoutItsProjectStaysUnstored(t *testing.T) {
	f := openingShell(t, "tabs")
	f.openFolder("/work/beta")
	beta := f.projectOf("/work/beta")
	f.run("core.project.activate", map[string]string{"id": f.projectOf("/work/alpha")})
	wantGeometry(t, f, beta, nil)
	f.host.geometry = someGeometry
	f.run("core.projects.browse", nil)
	f.run("core.home.open", map[string]string{"project": beta})
	wantGeometry(t, f, f.projectOf("/work/alpha"), nil)
}

// A closing window stores its geometry before the host ends it.
func TestAClosingWindowStoresItsGeometry(t *testing.T) {
	f := openingShell(t, "windows")
	f.host.geometry = someGeometry
	f.shell.Event("project-close-request", nil)
	f.settle()
	wantGeometry(t, f, f.projectOf("/work/alpha"), someGeometry)
	state, closing := slices.Index(f.host.calls, "windowState"), slices.Index(f.host.calls, "windowClose")
	if state < 0 || closing < state {
		t.Fatalf("the calls are %v", f.host.calls)
	}
}

// The project home names no project in the address of the window, so a new start of the workbench, such as the apply of a plugin change,
// starts at the project home (docs/spec/installation.md#applying-a-change).
func TestTheHomeNamesNoProjectInTheAddress(t *testing.T) {
	f := openingShell(t, "tabs")
	if alpha := f.projectOf("/work/alpha"); f.host.located != alpha {
		t.Fatalf("the window shows %s, want %s", f.host.located, alpha)
	}
	f.run("core.projects.browse", nil)
	if f.host.located != "" {
		t.Fatalf("the address of the project home names the project %s", f.host.located)
	}
}

// A new start of the workbench at the project home, such as the apply of a plugin change, draws no project and keeps the way back to the
// project that the window holds (docs/spec/installation.md#applying-a-change, F1149-1).
func TestANewStartAtTheProjectHomeReturnsToTheProjectOfTheWindow(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	id := project["id"].(string)
	stored := &storedHost{projects: []map[string]any{project}, open: []string{id}, library: id}
	f := newShell(t, stored)
	f.settle()
	f.run("core.projects.browse", nil)
	if stored.located != "" || stored.held != id {
		t.Fatalf("the project home shows the project %q and holds %q, want no project and %s", stored.located, stored.held, id)
	}
	f.run("core.project.activate", map[string]string{"id": id})
	if stored.located != id {
		t.Fatalf("the window names %q after the way back, not %s", stored.located, id)
	}
}

// A library address of a project that no window holds open gives the project home no way back.
func TestALibraryAddressOfAProjectThatNoWindowHoldsHasNoWayBack(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "notes"))
	id := project["id"].(string)
	stored := &storedHost{projects: []map[string]any{project}, library: id}
	f := newShell(t, stored)
	f.settle()
	f.run("core.projects.browse", nil)
	if stored.held != "" {
		t.Fatalf("the project home holds %q, which no window holds open", stored.held)
	}
}

// A content card of the grid that declares no tab starts as an empty card in a new space (docs/spec/plugins.md#environmentjson,
// F1148-2).
func TestANewSpaceStartsWithTheEmptyCardOfTheGrid(t *testing.T) {
	env := string(environment(t))
	declared := `"tabs":[{"plugin":"boxprobe","title":"www 문서"}]`
	compact, err := json.Marshal(json.RawMessage(env))
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(compact), declared) {
		t.Fatalf("the test environment declares no tab of boxprobe: %s", compact)
	}
	f := newShell(t, &storedHost{common: map[string]any{"projectOpening": "tabs"}, environment: []byte(strings.Replace(string(compact), declared, `"tabs":[]`, 1))})
	f.openFolder("/work/alpha")
	stored, err := json.Marshal(f.host.projects)
	if err != nil {
		t.Fatal(err)
	}
	if want := `"card":"boxprobe","data":{"activeId":null,"tabs":[]}`; !strings.Contains(string(stored), want) {
		t.Fatalf("the new space holds no empty card boxprobe: %s", stored)
	}
}

// Replace mode opens a project in the window of the shown project: the shown project leaves the window, stays in the registry, and
// opens in no other window (docs/spec/projects.md#settings).
func TestTheReplaceModeOpensAProjectInPlaceOfTheShownProject(t *testing.T) {
	f := openingShell(t, "replace")
	f.openFolder("/work/beta")
	alpha, beta := f.projectOf("/work/alpha"), f.projectOf("/work/beta")
	if got := f.lastOpen(); got.ID != beta || got.Separate {
		t.Fatalf("the second open is %+v", got)
	}
	if f.host.windows != 0 || f.host.located != beta {
		t.Fatalf("the replace made %d windows and the window shows %s", f.host.windows, f.host.located)
	}
	if _, owned := f.host.owners[alpha]; owned {
		t.Fatal("the replaced project keeps its window")
	}
	if f.host.project(alpha) == nil {
		t.Fatal("the replaced project left the registry")
	}
}

// The card that workspace.focus names is focused in a new space, an empty card too, so the window has a focused card after the project
// opens (docs/spec/plugins.md#environmentjson).
func TestTheFocusCardOfTheEnvironmentIsFocusedInANewSpace(t *testing.T) {
	env := string(environment(t))
	declared := `"tabs":[{"plugin":"boxprobe","title":"www 문서"}]`
	compact, err := json.Marshal(json.RawMessage(env))
	if err != nil {
		t.Fatal(err)
	}
	// The environment makes boxprobe an empty card and names it as the focus card.
	focused := strings.Replace(strings.Replace(string(compact), declared, `"tabs":[]`, 1), `"focus":"textprobe"`, `"focus":"boxprobe"`, 1)
	if !strings.Contains(focused, `"focus":"boxprobe"`) {
		t.Fatalf("the test environment names no focus card textprobe: %s", compact)
	}
	f := newShell(t, &storedHost{common: map[string]any{"projectOpening": "tabs"}, environment: []byte(focused)})
	f.openFolder("/work/alpha")
	grid := status[struct {
		Cards []struct {
			ID      string `json:"id"`
			Focused bool   `json:"focused"`
		} `json:"cards"`
	}](t, f, "core.grid")
	for _, card := range grid.Cards {
		if card.Focused {
			if card.ID != "boxprobe" {
				t.Fatalf("the focused card is %s, want the focus card boxprobe of the environment", card.ID)
			}
			return
		}
	}
	t.Fatalf("no card of the new space is focused: %+v", grid.Cards)
}
