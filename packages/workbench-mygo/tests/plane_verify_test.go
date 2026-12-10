package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/egoist/mygo/ui"
	host "github.com/soksak-app/core/packages/host/go/src"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// placingHost is a host that applies each declared surface, moved by moved, and answers the buttons of the window at the middle
// of the first row.
type placingHost struct {
	surfaceHost
	moved float64
	// unanswered, when it is set, holds the answer of a placement until it opens.
	unanswered *gate
	// refusal, when it is set, is the error that answers a placement.
	refusal error
	// answered is the last answer of a placement. presented, when it is set, answers a placement in its place: the mygo host answers
	// with the boxes where the frame that it presented put the views, and the elements of that frame place them
	// (docs/spec/hosts.md#native-views).
	answered, presented json.RawMessage
	// controls, when it is set, is the area of the window buttons that a placement answers in place of x 12 with width 52.
	controls map[string]any
}

func placingShell(t *testing.T) (*shellFixture, *placingHost) {
	t.Helper()
	stored := &placingHost{surfaceHost: surfaceHost{window: workbench.WindowView{Visible: true, Scale: 2, Width: 1200, Height: 800}}}
	stored.calls = map[string]workbench.HostCall{
		"syncSurfaces": func(_ context.Context, argument json.RawMessage) (any, error) {
			var raw struct {
				Surfaces []map[string]any `json:"surfaces"`
			}
			if err := json.Unmarshal(argument, &raw); err != nil {
				return nil, err
			}
			placements := []any{}
			for _, surface := range raw.Surfaces {
				// The framework stands the view on the device pixels nearest the slot.
				x, y := surface["x"].(float64), surface["y"].(float64)
				scale := stored.window.Scale
				left, top := math.Round(x*scale)/scale, math.Round(y*scale)/scale
				right, bottom := math.Round((x+surface["w"].(float64))*scale)/scale, math.Round((y+surface["h"].(float64))*scale)/scale
				placement := map[string]any{"id": surface["id"], "visible": surface["visible"],
					"x": left + stored.moved, "y": top, "w": max(right-left, 0), "h": max(bottom-top, 0)}
				// A visible placement names the backing scale whose device pixels the host seated the surface on.
				if surface["visible"] == true {
					placement["scale"] = scale
				}
				placements = append(placements, placement)
			}
			// AppKit centers the window buttons in the title bar height, which is the declared first row here.
			row := declaredStartRow()
			controls := map[string]any{"x": 12, "y": (row - 16) / 2, "w": 52, "h": 16}
			if stored.controls != nil {
				controls = stored.controls
			}
			return map[string]any{"ticket": 1, "placements": placements, "chrome": map[string]any{"controls": controls, "row": row}}, nil
		},
		"presentSurfaces": func(_ context.Context, argument json.RawMessage) (any, error) {
			if stored.unanswered != nil {
				stored.unanswered.wait()
			}
			if stored.refusal != nil {
				return nil, stored.refusal
			}
			var request struct {
				Placements json.RawMessage `json:"placements"`
			}
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			if stored.presented != nil {
				request.Placements = stored.presented
			}
			stored.answered = request.Placements
			return request.Placements, nil
		},
	}
	f := surfaceShellOn(t, installedDocument, &stored.surfaceHost)
	return f, stored
}

// resized draws the window at width until the placement that it starts has its answer.
func resized(f *shellFixture, width int) {
	f.t.Helper()
	f.tester.SetSize(width, 800)
	for range 2 {
		f.pending.drain(f.t)
		f.tester.Frame()
	}
	f.pending.drain(f.t)
}

func verifyRow(t *testing.T, status workbench.VerifyStatus, prefix string) workbench.VerifyRow {
	t.Helper()
	for _, row := range status.Rows {
		if strings.HasPrefix(row.Name, prefix) {
			return row
		}
	}
	t.Fatalf("no row %s in %+v", prefix, status.Rows)
	return workbench.VerifyRow{}
}

// A plane that the window drew and the host applied has the rows of the page workbench, and each of them passes.
func TestTheVerificationReadsTheDrawnPlane(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	// These measure a plane with one card and one surface. The other checks of the page workbench are listed as skipped.
	for _, name := range []string{"V2 ", "V4 ", "V7a ", "V7b ", "V10 ", "R ", "D ", "T5 ", "W "} {
		verifyRow(t, verify, name)
	}
	if verify.Failed != 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
}

// A drawn rule reaches the padding of the plane and no further, and the margin of the check is that padding: a margin wider than the
// reach of the rule would pass a rule 1 px past the padding.
func TestTheRuleMarginIsThePaddingThatARuleReaches(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	note := verifyRow(t, status[workbench.VerifyStatus](t, f, "core.verify"), "R ").Note
	if !regexp.MustCompile(`^최대 ([1-9][0-9.]*)px · 여백 ([0-9.]+)px$`).MatchString(note) {
		t.Fatalf("the row R says %q", note)
	}
	values := regexp.MustCompile(`[0-9.]+`).FindAllString(note, -1)
	if values[0] != values[1] {
		t.Fatalf("a rule reaches %s and the margin is %s", values[0], values[1])
	}
}

// A placement that the host never answers skips the rows that wait for it until the bound, and then fails: a check that keeps skipping
// it answers no failure for a window whose views stay in the old place.
func TestTheVerificationFailsAPlacementTheHostLeavesUnanswered(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	stored.unanswered = newGate()
	t.Cleanup(func() { stored.unanswered.open() })
	resized(f, 900)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	skipped := false
	for _, row := range verify.Skipped {
		skipped = skipped || strings.HasPrefix(row.Name, "V7a ")
	}
	if !skipped || verify.Failed != 0 {
		t.Fatalf("a placement within the bound: V7a skipped %v, failed %+v", skipped, failedRows(verify))
	}
	// A later size waits behind the placement, so it does not start the bound again.
	stored.now = stored.now.Add(workbench.LatePlacement - time.Millisecond)
	resized(f, 800)
	stored.now = stored.now.Add(time.Millisecond)
	verify = status[workbench.VerifyStatus](t, f, "core.verify")
	if got := verifyRow(t, verify, "V7a "); got.OK || verify.Failed == 0 || !strings.Contains(got.Note, "3000 ms") {
		t.Fatalf("a placement past the bound: V7a %+v, failed %+v", got, failedRows(verify))
	}
}

// The frame that a placement presents on the mygo host is a frame after the one that asked for it, and the elements of that frame
// place the views (docs/spec/hosts.md#native-views). When a frame drew other lines while the placement ran, its answer states where
// those lines stand: the placement owes the place of what the window draws now, so the rows that compare the plane with a placement
// wait for the next one, which the frame after the answer starts and then measure it.
func TestAPlacementWhoseFrameDrewOtherLinesIsOwedAgain(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	drawnAt1000 := stored.answered
	held := newGate()
	t.Cleanup(func() {
		if stored.unanswered != nil {
			held.open()
		}
	})
	stored.unanswered = held
	resized(f, 900)
	// The shake goes back to 1000 while the placement of 900 runs, and the host presents the frame that drew 1000.
	stored.presented = drawnAt1000
	f.tester.SetSize(1000, 800)
	f.tester.Frame()
	f.pending.drain(t)
	stored.unanswered = nil
	held.open()
	f.pending.drain(t)
	if verify := status[workbench.VerifyStatus](t, f, "core.verify"); verify.Failed != 0 {
		t.Fatalf("a placement answered by a frame of other lines fails %+v", failedRows(verify))
	}
	stored.presented = nil
	for range 2 {
		f.tester.Frame()
		f.pending.drain(t)
	}
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	for _, name := range []string{"V7a ", "V7b "} {
		if !verifyRow(t, verify, name).OK {
			t.Fatalf("the placement after the answer: %+v", failedRows(verify))
		}
	}
	if verify.Failed != 0 {
		t.Fatalf("the placement after the answer fails %+v", failedRows(verify))
	}
}

// core.grid states its lines where they stand in the plane, so a position that it states is a position that core.boundary.move takes.
func TestTheGridStatesItsLinesWhereTheyStand(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	read := func() (grid struct {
		Width, Height float64
		Lines         map[string][]float64
	}) {
		return status[struct {
			Width, Height float64
			Lines         map[string][]float64
		}](t, f, "core.grid")
	}
	grid := read()
	x, y := grid.Lines["x"], grid.Lines["y"]
	if x[0] != 0 || x[len(x)-1] != grid.Width || y[0] != 0 || y[len(y)-1] != grid.Height {
		t.Fatalf("the grid of %vx%v has the lines %v", grid.Width, grid.Height, grid.Lines)
	}
	target := x[1] - 60.25
	f.answerText("core.boundary.move", map[string]any{"axis": "x", "line": 1, "position": target})
	f.settle()
	if got := read().Lines["x"][1]; math.Abs(got-target) > 1e-6 {
		t.Fatalf("a line asked to stand at %v stands at %v", target, got)
	}
}

// The answer of a placement posts the verification of its watcher, and a window can close before that step runs. A window without a
// plane verifies nothing, so the step reads no plane.
func TestThePlacementAnsweredAfterACloseVerifiesNoPlane(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	var last workbench.VerifyStatus
	if _, err := f.shell.Registry().Answer("status.watch", json.RawMessage(`{"name":"core.verify"}`), func(_ string, value any) {
		text, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		last = workbench.VerifyStatus{}
		if err := json.Unmarshal(text, &last); err != nil {
			t.Fatal(err)
		}
	}); err != nil {
		t.Fatal(err)
	}
	if len(last.Rows) == 0 {
		t.Fatalf("the plane has no rows before the close: %+v", last)
	}
	stored.unanswered = newGate()
	resized(f, 900)
	raw, err := json.Marshal(map[string]string{"id": f.host.projects[0]["id"].(string)})
	if err != nil {
		t.Fatal(err)
	}
	f.shell.Registry().RunLater("core.project.close", raw, func(any, error) {})
	f.pending.drain(t)
	f.shell.Closed()
	stored.unanswered.open()
	f.pending.drain(t)
	if status[any](t, f, "core.project") != nil {
		t.Fatal("the project is still shown")
	}
	if last.Failed != 0 || len(last.Rows) != 0 {
		t.Fatalf("core.verify without a plane is %+v", last)
	}
}

// A placement that the host refused has its answer: the row of the refusal states it, and V7a does not call it unanswered.
func TestARefusedPlacementIsNotUnanswered(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	stored.refusal = errors.New("the host refused")
	resized(f, 900)
	stored.now = stored.now.Add(workbench.LatePlacement)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	for _, row := range failedRows(verify) {
		if strings.HasPrefix(row.Name, "V7a ") {
			t.Fatalf("V7a is %+v", row)
		}
	}
	if got := verifyRow(t, verify, "Surface presentation"); got.OK || got.Note != "the host refused" {
		t.Fatalf("the refusal is %+v", got)
	}
}

// A visible placement that the host answers without the backing scale that seated it stands on no grid, so the presentation of the
// placement fails and names it.
func TestAPlacementWithoutItsScaleFailsThePresentation(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	var placements []map[string]any
	if err := json.Unmarshal(stored.answered, &placements); err != nil {
		t.Fatal(err)
	}
	unscaled := ""
	for _, placement := range placements {
		if placement["visible"] == true {
			delete(placement, "scale")
			unscaled = placement["id"].(string)
			break
		}
	}
	if unscaled == "" {
		t.Fatalf("the answer %s has no visible placement", stored.answered)
	}
	presented, err := json.Marshal(placements)
	if err != nil {
		t.Fatal(err)
	}
	stored.presented = presented
	resized(f, 900)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	want := "surface placement " + unscaled + " has invalid scale 0"
	if got := verifyRow(t, verify, "Surface presentation"); got.OK || got.Note != want {
		t.Fatalf("the presentation of a placement without its scale is %+v", got)
	}
}

// failedRows holds the rows of a status that failed.
func failedRows(verify workbench.VerifyStatus) []workbench.VerifyRow {
	out := []workbench.VerifyRow{}
	for _, row := range verify.Rows {
		if !row.OK {
			out = append(out, row)
		}
	}
	return out
}

// A surface that the host applied elsewhere than the workbench declared fails the rows that read the answer of the host.
func TestTheVerificationStatesAPlacementThatTheHostMoved(t *testing.T) {
	f, stored := placingShell(t)
	stored.moved = 3
	resized(f, 1000)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if verifyRow(t, verify, "V7b ").OK || verify.Failed == 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
}

// V7a measures the slot that the window drew, and not the box that the workbench computed: a slot elsewhere fails it.
func TestTheVerificationMeasuresTheDrawnSlot(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	if verify := status[workbench.VerifyStatus](t, f, "core.verify"); !verifyRow(t, verify, "V7a ").OK {
		t.Fatalf("core.verify is %+v", verify)
	}
	var moved int
	var move func(nodes []ui.ElementNode)
	move = func(nodes []ui.ElementNode) {
		for index := range nodes {
			if _, ok := nodes[index].Key.(workbench.SurfaceSlot); ok {
				nodes[index].Bounds.X += 5
				moved++
			}
			move(nodes[index].Children)
		}
	}
	f.treeEdit = move
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if moved == 0 {
		t.Fatal("the element tree holds no slot of a surface")
	}
	if verifyRow(t, verify, "V7a ").OK || verify.Failed == 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
}

// The slot stands where the frame declared it at any size of the window, also in a card too small for its rows.
func TestTheDrawnSlotFollowsEverySize(t *testing.T) {
	f, stored := placingShell(t)
	for _, size := range [][2]int{{1000, 700}, {700, 300}, {400, 200}, {200, 120}, {120, 80}, {80, 60}, {40, 30}} {
		stored.window.Width, stored.window.Height = float64(size[0]), float64(size[1])
		f.tester.SetSize(size[0], size[1])
		f.settle()
		verify := status[workbench.VerifyStatus](t, f, "core.verify")
		for _, row := range verify.Rows {
			if !row.OK {
				t.Errorf("%v: %s: %s", size, row.Name, row.Note)
			}
		}
	}
}

// A section surface stands where the sidebar drew its body: the box that the sidebar computes is the slot of the window.
func TestTheVerificationMeasuresASectionSlot(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if row := verifyRow(t, verify, "V7a "); !row.OK {
		t.Fatalf("core.verify is %+v", row)
	}
}

// core.surfaces states where the host applied the surface, which is not where the workbench declared it.
func TestTheSurfaceStatusStatesWhatTheHostApplied(t *testing.T) {
	f, stored := placingShell(t)
	stored.moved = 3
	resized(f, 1000)
	surfaces := status[[]struct {
		Declared, Applied *struct{ X, Y, W, H float64 }
	}](t, f, "core.surfaces")
	if len(surfaces) == 0 {
		t.Fatal("core.surfaces holds no surface")
	}
	for _, surface := range surfaces {
		if surface.Applied == nil || surface.Declared == nil || surface.Applied.X-surface.Declared.X < 2.5 {
			t.Fatalf("declared %+v applied %+v", surface.Declared, surface.Applied)
		}
	}
}

// A frame verifies nothing while nobody watches: the verification runs at a read, over the plane that the last frame drew.
func TestAFrameReadsNoElementTree(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	reads := f.treeReads
	for range 3 {
		f.tester.Frame()
		f.pending.drain(t)
	}
	if f.treeReads != reads {
		t.Fatalf("three frames read the element tree %d times", f.treeReads-reads)
	}
	if verify := status[workbench.VerifyStatus](t, f, "core.verify"); len(verify.Rows) == 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
	if f.treeReads == reads {
		t.Fatal("the read did not verify")
	}
}

// A watcher of core.verify receives the result of a frame without reading it.
func TestAWatchOfTheVerificationFollowsTheFrames(t *testing.T) {
	f, stored := placingShell(t)
	var values []workbench.VerifyStatus
	if _, err := f.shell.Registry().Answer("status.watch", json.RawMessage(`{"name":"core.verify"}`), func(_ string, value any) {
		text, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		var verify workbench.VerifyStatus
		if err := json.Unmarshal(text, &verify); err != nil {
			t.Fatal(err)
		}
		values = append(values, verify)
	}); err != nil {
		t.Fatal(err)
	}
	stored.moved = 3
	resized(f, 1000)
	for _, value := range values {
		if value.Failed > 0 {
			return
		}
	}
	t.Fatalf("the watcher received %+v", values)
}

// The verification of a settled plane asks for no frame, or each frame would ask for the next.
func TestASettledPlaneAsksForNoFrame(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	f.tester.Frame()
	f.pending.drain(t)
	frames := f.frames
	for range 3 {
		f.tester.Frame()
		f.pending.drain(t)
	}
	if f.frames != frames {
		t.Fatalf("the settled plane asked for %d frames", f.frames-frames)
	}
}

// Without a drawn plane nothing is verified, and a row of the plane that was drawn before does not stay.
func TestTheHomeHasNoVerificationRows(t *testing.T) {
	f := newShell(t, &storedHost{})
	verify := status[*workbench.VerifyStatus](t, f, "core.verify")
	if verify != nil && len(verify.Rows) != 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
}

// The setting dim reaches the host: a surface outside the focused card is declared dimmed, and a change of the focus places the
// surfaces again.
func TestTheHostDimsTheSurfaceOutsideTheFocus(t *testing.T) {
	f, stored := surfaceShell(t)
	cards := f.tabbedCards()
	if len(cards) < 2 {
		t.Fatalf("the shell has the cards %v", cards)
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"dim": true}})
	f.settle()
	dimmed := func() (dim, bright int) {
		for _, surface := range stored.lastSurfaces(t) {
			if surface["dim"] == true {
				dim++
			} else {
				bright++
			}
		}
		return dim, bright
	}
	if dim, bright := dimmed(); dim != len(cards)-1 || bright != 1 {
		t.Fatalf("the last request dims %d and leaves %d", dim, bright)
	}
	if verify := status[workbench.VerifyStatus](t, f, "core.verify"); !verifyRow(t, verify, "V7a ").OK {
		t.Fatalf("core.verify is %+v", verify)
	}
	before := len(stored.requests)
	f.run("core.card.focus", map[string]string{"card": cards[0]})
	f.settle()
	f.run("core.card.focus", map[string]string{"card": cards[1]})
	f.settle()
	if len(stored.requests) == before {
		t.Fatal("a change of the focus placed no surface")
	}
}

// A verification that could not run does not leave the answer of the verification before it: a check reads a failure and the reason.
func TestAVerificationThatCannotRunIsAFailure(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	if verify := status[workbench.VerifyStatus](t, f, "core.verify"); verify.Failed != 0 || len(verify.Rows) == 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
	stored.window.Scale = 0
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if verify.Failed == 0 || !strings.Contains(verifyRow(t, verify, "Verification").Note, "device pixel ratio") {
		t.Fatalf("core.verify is %+v", verify)
	}
	f.pending.drain(t)
	if len(f.lines) == 0 && len(f.host.written("workbench.record.error")) == 0 {
		t.Fatal("the failed verification reported nothing")
	}
}

// The shell answers core.contributions: the contributions of the installed plugins, which the page workbench states too.
func TestTheShellAnswersItsContributions(t *testing.T) {
	f, _ := surfaceShell(t)
	if _, err := f.shell.Registry().Read("core.contributions"); err != nil {
		t.Fatal(err)
	}
}

// A check that has nothing to measure is no pass: it is listed as skipped and counts in no row and in no failure.
func TestACheckWithNothingToMeasureIsSkipped(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	for _, name := range []string{"V7c ", "V8 "} {
		for _, row := range verify.Rows {
			if strings.HasPrefix(row.Name, name) {
				t.Fatalf("%s is a row: %+v", name, row)
			}
		}
		found := false
		for _, skipped := range verify.Skipped {
			found = found || strings.HasPrefix(skipped.Name, name) && skipped.Note != ""
		}
		if !found {
			t.Fatalf("%s is not skipped: %+v", name, verify.Skipped)
		}
	}
	if verify.Failed != 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
}

// core.modal states the open modal as the page workbench does, with no document on a host that has no modal web view.
func TestTheModalStatusStatesTheOpenModal(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	if got := f.status("core.modal"); got != "null" {
		t.Fatalf("core.modal is %s with no modal", got)
	}
	f.click("core.card.add", f.tabbedCards()[0])
	if got, want := f.status("core.modal"), `{"id":"picker","mode":"menu","document":null,"plugin":null}`; got != want {
		t.Fatalf("core.modal is %s, want %s", got, want)
	}
	f.run("core.picker.close", nil)
	f.settle()
	if got := f.status("core.modal"); got != "null" {
		t.Fatalf("core.modal is %s after the menu closed", got)
	}
	// The settings tab is a tab of the main window, not a modal (docs/spec/settings.md#settings-tab), so it leaves core.modal null.
	f.run("core.settings.open", nil)
	f.settle()
	if got := f.status("core.modal"); got != "null" {
		t.Fatalf("core.modal is %s with the settings tab open, want null", got)
	}
}

// core.grid states the sides that a card presents.
func TestTheGridStatesTheSidesOfACard(t *testing.T) {
	f, card := cardSidebar(t, "left")
	f.settle()
	var grid struct {
		Cards []struct {
			ID       string `json:"id"`
			Sidebars map[string]struct {
				Set       *string  `json:"set"`
				Size      float64  `json:"size"`
				Collapsed bool     `json:"collapsed"`
				ShownSize *float64 `json:"shownSize"`
			} `json:"sidebars"`
		} `json:"cards"`
	}
	if err := json.Unmarshal([]byte(f.status("core.grid")), &grid); err != nil {
		t.Fatal(err)
	}
	for _, drawn := range grid.Cards {
		if drawn.ID != card {
			continue
		}
		left, ok := drawn.Sidebars["left"]
		if !ok || left.Set == nil || left.Size <= 0 || left.ShownSize == nil {
			t.Fatalf("the sides of the card are %+v", drawn.Sidebars)
		}
		// The shown size is the width of the column. The status line spans the column inside the line of its inner edge, the border of
		// the sidebarCard, as .card-sidebar holds .card-sidebar__status on the page (F1987-42.16), so the column is the line and that border.
		box := f.box("core.card.sidebar.status", card+":left")
		if column := float64(box.W) + cardBorder; *left.ShownSize != column {
			t.Fatalf("the side states %v and the window drew a column of %v", *left.ShownSize, column)
		}
		return
	}
	t.Fatalf("core.grid has no card %s", card)
}

// The step after a frame outlives a close of the project: the window goes on and its watcher still waits for the result of that
// frame. A window without a plane verifies nothing, as the next frame of the project home will state.
func TestTheStepAfterAFrameReadsAClosedProjectAsNoPlane(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	var last workbench.VerifyStatus
	if _, err := f.shell.Registry().Answer("status.watch", json.RawMessage(`{"name":"core.verify"}`), func(_ string, value any) {
		text, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		last = workbench.VerifyStatus{}
		if err := json.Unmarshal(text, &last); err != nil {
			t.Fatal(err)
		}
	}); err != nil {
		t.Fatal(err)
	}
	if len(last.Rows) == 0 {
		t.Fatalf("the plane has no rows before the close: %+v", last)
	}
	// The frame posts its step, and the close finishes before that step runs.
	f.tester.Frame()
	var posted []func()
	for len(f.pending) > 0 {
		posted = append(posted, <-f.pending)
	}
	if len(posted) == 0 {
		t.Fatal("the frame posted no step")
	}
	var answered error
	done := false
	raw, err := json.Marshal(map[string]string{"id": f.host.projects[0]["id"].(string)})
	if err != nil {
		t.Fatal(err)
	}
	f.shell.Registry().RunLater("core.project.close", raw, func(_ any, err error) { answered, done = err, true })
	f.pending.drain(t)
	if done {
		t.Fatalf("the close answered %v before the frame that shows it", answered)
	}
	for _, step := range posted {
		step()
	}
	if last.Failed != 0 || len(last.Rows) != 0 {
		t.Fatalf("core.verify without a plane is %+v", last)
	}
	f.settle()
	if !done || answered != nil {
		t.Fatalf("after the frame of the project home the close answered %v, done %t", answered, done)
	}
}

// A read between a change of the plane and the next frame finds a frame of the plane that left, so it states no rows of it. The rows
// come back with the frame of the new plane. The activation restores the focus ring of the space, so it answers after that frame
// placed the surfaces and the host answered the keyboard call (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
func TestAReadBeforeTheFrameOfAnotherPlaneStatesNoRows(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	other := f.host.projects[0]["activeSpaceId"].(string)
	f.answerText("core.space.add", nil)
	f.settle()
	if f.host.projects[0]["activeSpaceId"] == other {
		t.Fatal("the new space is not active")
	}
	var answered error
	done := false
	raw, err := json.Marshal(map[string]string{"id": other})
	if err != nil {
		t.Fatal(err)
	}
	f.shell.Registry().RunLater("core.space.activate", raw, func(_ any, err error) { answered, done = err, true })
	f.pending.drain(t)
	if done {
		t.Fatalf("the activation answered %v before the frame of the plane", answered)
	}
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if verify.Failed != 0 || len(verify.Rows) != 0 {
		t.Fatalf("core.verify before the frame of the plane is %+v", verify)
	}
	f.settle()
	f.settle()
	if !done || answered != nil {
		t.Fatalf("after the frame of the plane the activation answered %v, done %t", answered, done)
	}
	verifyRow(t, status[workbench.VerifyStatus](t, f, "core.verify"), "V2 ")
}

// shownError reads the error that the workbench shows, or "" when it shows none.
func shownError(t *testing.T, f *shellFixture) string {
	t.Helper()
	shown, err := readWorkbenchErrorStatus(f.shell.Registry())
	if err != nil {
		t.Fatal(err)
	}
	if text, ok := shown.(*string); ok && text != nil {
		return *text
	}
	return ""
}

// A read of the verification reads the window, and the step that gives a watcher the result of a frame can run after the window
// closed. A window that closed has no screen and nothing to verify, so the read shows no failure.
func TestAVerificationOfAClosedWindowShowsNoFailure(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	stored.windowFailure = &host.RPCError{Code: 1003, Message: `window "main" does not exist`}
	status[workbench.VerifyStatus](t, f, "core.verify")
	if text := shownError(t, f); text != "" {
		t.Fatalf("the closed window shows %q", text)
	}
}

// The status that reads the window answers null for a window that closed, and shows no failure.
func TestTheWorkbenchStatusOfAClosedWindowShowsNoFailure(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	stored.windowFailure = &host.RPCError{Code: 1003, Message: `window "main" does not exist`}
	shown, err := f.shell.Registry().Read("core.window.workbench")
	if err != nil {
		t.Fatal(err)
	}
	if shown != nil {
		t.Fatalf("the status of a closed window is %v", shown)
	}
	if text := shownError(t, f); text != "" {
		t.Fatalf("the closed window shows %q", text)
	}
}

// Any other failure to read the window stays a failure that the workbench shows.
func TestAReadOfAnOpenWindowThatFailsIsShown(t *testing.T) {
	for _, name := range []string{"core.verify", "core.window.workbench"} {
		t.Run(name, func(t *testing.T) {
			f, stored := placingShell(t)
			resized(f, 1000)
			stored.windowFailure = errors.New("the window state cannot be read")
			if _, err := f.shell.Registry().Read(name); err != nil {
				t.Fatal(err)
			}
			if text := shownError(t, f); text != "the window state cannot be read" {
				t.Fatalf("the workbench shows %q", text)
			}
		})
	}
}

// core.grid states the cards as the layout states them, between points too: it reads the data that every host shares, and where a window
// draws a card is its own matter.
func TestTheGridStatesTheCardsOfTheLayout(t *testing.T) {
	f, _ := surfaceShell(t)
	grid := status[struct {
		Gap   float64              `json:"gap"`
		Lines map[string][]float64 `json:"lines"`
		Cards []struct {
			ID   string  `json:"id"`
			RawY float64 `json:"y"`
			RawH float64 `json:"h"`
			R0   int     `json:"r0"`
			R1   int     `json:"r1"`
		} `json:"cards"`
	}](t, f, "core.grid")
	fractional := 0
	for _, card := range grid.Cards {
		top, bottom := grid.Lines["y"][card.R0], grid.Lines["y"][card.R1]
		if card.R0 != 0 {
			top += grid.Gap / 2
		}
		if card.R1 != len(grid.Lines["y"])-1 {
			bottom -= grid.Gap / 2
		}
		if math.Abs(card.RawY-top) > 1e-6 || math.Abs(card.RawY+card.RawH-bottom) > 1e-6 {
			t.Errorf("the card %s is at %v height %v, its lines %v and %v", card.ID, card.RawY, card.RawH, top, bottom)
		}
		if bottom != math.Round(bottom) {
			fractional++
		}
	}
	if fractional == 0 {
		t.Fatalf("every card of %+v ends on a whole point, so the test shows nothing", grid)
	}
}

// A failed verification of the drawn plane is one error record at the place verify that names each failed row, and a read that
// measures the same line writes nothing more (docs/spec/surface-composition.md#failure-behavior).
// contract: verify.failure-is-recorded
func TestAFailedVerificationIsRecordedOnce(t *testing.T) {
	f, stored := placingShell(t)
	stored.moved = 3
	resized(f, 1000)
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if verify.Failed == 0 {
		t.Fatalf("core.verify is %+v", verify)
	}
	status[workbench.VerifyStatus](t, f, "core.verify")
	failed := []string{}
	for _, row := range verify.Rows {
		if !row.OK {
			failed = append(failed, row.Name+" ("+row.Note+")")
		}
	}
	want := shownRecord{"verify", fmt.Sprintf("%d fail — %s", verify.Failed, strings.Join(failed, " · "))}
	var got []shownRecord
	for _, record := range f.shownRecords() {
		if record.where == "verify" {
			got = append(got, record)
		}
	}
	if len(got) != 1 || got[0] != want {
		t.Fatalf("the records are %+v, want %+v", got, want)
	}
}

// A verification whose line is the last line that the workbench wrote writes no record, also after layout runs between the two: the
// workbench keeps its last line for its life (docs/spec/surface-composition.md#failure-behavior).
// contract: verify.same-line-across-runs-is-recorded-once
func TestTheSameVerificationLineAcrossLayoutRunsIsRecordedOnce(t *testing.T) {
	f, stored := placingShell(t)
	resized(f, 1000)
	stored.refusal = errors.New("the host refused")
	resized(f, 900)
	first := status[workbench.VerifyStatus](t, f, "core.verify")
	resized(f, 1000)
	resized(f, 900)
	second := status[workbench.VerifyStatus](t, f, "core.verify")
	if fmt.Sprint(failedRows(first)) != fmt.Sprint(failedRows(second)) || len(failedRows(first)) == 0 {
		t.Fatalf("the failed rows differ across the runs: %+v and %+v", first, second)
	}
	var got []shownRecord
	for _, record := range f.shownRecords() {
		if record.where == "verify" {
			got = append(got, record)
		}
	}
	if len(got) != 1 {
		t.Fatalf("the records of the same line across runs are %+v", got)
	}
}

// T5 counts an empty card only when the layout can close it: the last content card that the last tab left stays as the empty card
// of the model and passes (docs/spec/example-model.md#empty-card, docs/spec/surface-composition.md#failure-behavior).
// contract: verify.empty-card-counts-only-a-closable-card
func TestT5AcceptsTheEmptyCardThatTheLayoutCannotClose(t *testing.T) {
	f, _ := placingShell(t)
	resized(f, 1000)
	next := func() string {
		for _, card := range f.tabbedCards() {
			if tabs := f.tabsOf(card); len(tabs) > 0 {
				return tabs[0].(map[string]any)["id"].(string)
			}
		}
		return ""
	}
	for tab := next(); tab != ""; tab = next() {
		f.run("core.tab.close", map[string]string{"tab": tab})
	}
	if cards := f.tabbedCards(); len(cards) != 1 {
		t.Fatalf("the cards after the close of every tab are %v", cards)
	}
	verify := status[workbench.VerifyStatus](t, f, "core.verify")
	if row := verifyRow(t, verify, "T5 "); !row.OK {
		t.Fatalf("T5 of the empty card that the layout cannot close is %+v", row)
	}
}
