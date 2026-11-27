package workbench_test

import (
	"fmt"
	"image/color"
	"math"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

var sidebarMetrics = workbench.SidebarMetrics{SectionHeadWeight: 600, SectionHeadFont: "system-ui", SectionHeadLine: 1.45, StatusGap: 6, StatusPad: 8, BorderWidth: 1, StatusText: 10, ChipOnMix: 0.22, HeadH: 32, FootH: 22, SectionMinH: 32, SectionDivider: 6, SectionHeadGap: 6, SectionHeadPad: 10, SectionHeadText: 11.5, FoldButton: 18, FoldIcon: 14, IconStroke: 1.3, FoldRadiusRatio: 0.5, FoldHoverMix: 0.1, SectionHeadMix: 0.03, SectionHeadHoverMix: 0.07}

func pixels(v int) *int { return &v }

func listFrame() workbench.SidebarFrame {
	return workbench.SidebarFrame{
		Sidebar: "left", Space: "spc-1", Layout: "list", Set: "set-1", Orientation: "vertical", Side: "left",
		Status: "왼쪽 창 사이드바",
		// Order is the section ids of the set in set order, as fill of the sidebars sets it.
		Order: []string{"fieldprobe.tree", "git.log"},
		Sections: []workbench.SidebarSection{
			{ID: "fieldprobe.tree", Name: "Files", Plugin: "fieldprobe", Height: 100},
			{ID: "git.log", Name: "Log", Plugin: "git", Fill: true},
		},
	}
}

func drawSidebar(frame *workbench.SidebarFrame, binder *workbench.Binder) *ui.Tester {
	var drag workbench.SectionDrag
	return ui.NewTester(func(c *ui.Context) {
		workbench.DrawSidebar(c, binder, &drag, *frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
	}, 240, 400)
}

func TestTheHeightsOfTheSectionsOfAList(t *testing.T) {
	section := func(s workbench.SidebarSection) workbench.SidebarSection { return s }
	cases := []struct {
		name     string
		sections []workbench.SidebarSection
		room     float32
		want     []float32
	}{
		{"an integer height is the height of the open section", []workbench.SidebarSection{{ID: "a", Height: 100}}, 400, []float32{100}},
		{"fill sections share the height that the others leave", []workbench.SidebarSection{{ID: "a", Height: 100}, {ID: "b", Fill: true}, {ID: "c", Fill: true}}, 400, []float32{100, 102, 102}},
		{"a folded fill section gives its room to the other fill sections", []workbench.SidebarSection{{ID: "a", Fill: true, Folded: true}, {ID: "b", Fill: true}}, 400, []float32{0, 336}},
		{"a stored size replaces the declared height of a fill section", []workbench.SidebarSection{section(workbench.SidebarSection{ID: "a", Fill: true, Size: pixels(50)}), {ID: "b", Fill: true}}, 400, []float32{50, 286}},
		{"an integer height gives way and a fill section keeps its minimum", []workbench.SidebarSection{{ID: "a", Height: 300}, {ID: "b", Fill: true}}, 200, []float32{104, 32}},
		{"an integer section gives way without a fill section", []workbench.SidebarSection{{ID: "a", Height: 100}, {ID: "b", Height: 100}}, 100, []float32{18, 18}},
	}
	for _, test := range cases {
		t.Run(test.name, func(t *testing.T) {
			got := workbench.SectionHeights(test.sections, sidebarMetrics, test.room)
			if len(got) != len(test.want) {
				t.Fatalf("heights %v, want %v", got, test.want)
			}
			for i := range got {
				if math.Abs(float64(got[i]-test.want[i])) > 0.01 {
					t.Fatalf("heights %v, want %v", got, test.want)
				}
			}
		})
	}
}

func TestAListSidebarDrawsItsHeadersAndFoldsASection(t *testing.T) {
	var calls []call
	frame := listFrame()
	tt := drawSidebar(&frame, recorder(t, &calls, sidebarCommands...))
	element(t, tt, "core.sidebar", "left")
	element(t, tt, "core.sidebar.section", "left/git.log")
	if name := element(t, tt, "core.sidebar.section.name", "left/git.log"); name.Label != "Log" {
		t.Fatalf("the name of the second section is %q", name.Label)
	}
	if name := element(t, tt, "core.sidebar.section.name", "left/git.log"); name.Bounds.X > sidebarMetrics.SectionHeadPad+2*sidebarMetrics.SectionHeadText {
		t.Fatalf("the header does not start with its chevron and its name: %+v", name.Bounds)
	}
	if header := element(t, tt, "core.sidebar.section.header", "left/git.log"); header.Actions&ui.ActionPress == 0 {
		t.Fatalf("the header takes no press: %+v", header)
	}
	press(t, tt, "core.sidebar.section.header", "left/git.log")
	want := []call{{"core.sidebar.section.fold", map[string]any{"sidebar": "left", "section": "git.log"}}}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("commands %+v, want %+v", calls, want)
	}
}

func TestASectionDrawsItsActionsAtTheRightEndOfItsHeader(t *testing.T) {
	frame := listFrame()
	frame.Sections[1].Actions = []workbench.SectionAction{{Icon: "plus", Label: "추가", Command: "git.add"}, {Icon: "more", Label: "더 보기", Command: "git.add"}}
	tt := drawSidebar(&frame, recorder(t, new([]call), sidebarCommands...))
	noteElementNames(tt.ElementTree())
	header := element(t, tt, "core.sidebar.section.header", "left/git.log")
	first := element(t, tt, "core.sidebar.section.action", "left/git.log/0")
	second := element(t, tt, "core.sidebar.section.action", "left/git.log/1")
	if first.Label != "추가" || second.Label != "더 보기" {
		t.Fatalf("action labels %q and %q", first.Label, second.Label)
	}
	if first.Actions&ui.ActionPress == 0 || second.Actions&ui.ActionPress == 0 {
		t.Fatalf("an action takes no press: %+v %+v", first, second)
	}
	right := header.Bounds.X + header.Bounds.W
	if math.Abs(float64(second.Bounds.X+second.Bounds.W-(right-sidebarMetrics.SectionHeadPad))) > 0.5 || first.Bounds.X >= second.Bounds.X {
		t.Fatalf("the actions are not at the right end of the header in declared order: header %+v, actions %+v %+v", header.Bounds, first.Bounds, second.Bounds)
	}
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.section.action", "left/fieldprobe.tree/0"); ok {
		t.Fatal("a section without actions draws an action")
	}
}

func TestAFoldedSectionKeepsOnlyItsHeader(t *testing.T) {
	seats := map[string]bool{}
	binder := recorder(t, new([]call), sidebarCommands...)
	frame := listFrame()
	frame.Sections[0].Folded = true
	tt := ui.NewTester(func(c *ui.Context) {
		workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400,
			func(_ *ui.Context, seat workbench.SidebarSeat) { seats[seat.SurfaceID] = seat.Visible })
	}, 240, 400)
	element(t, tt, "core.sidebar.section.header", "left/fieldprobe.tree")
	if visible, ok := seats["spc-1/left/fieldprobe.tree"]; !ok || visible {
		t.Fatalf("a folded section keeps its seat without a body: %v", seats)
	}
	if !seats["spc-1/left/git.log"] {
		t.Fatalf("the open section draws no body: %v", seats)
	}
	if divider := element(t, tt, "core.sidebar.section.divider", "left/git.log").Bounds; divider.W != 0 || divider.H != 0 {
		t.Fatalf("a divider next to a folded section has the place %+v", divider)
	}
}

func TestTheSeatsOfASidebarNameEverySectionWithItsVisibility(t *testing.T) {
	frame := listFrame()
	frame.Sections[0].Folded = true
	want := []workbench.SidebarSeat{
		{SurfaceID: "spc-1/left/fieldprobe.tree", Section: "fieldprobe.tree", Sidebar: "left", Plugin: "fieldprobe", Title: "Files", Visible: false},
		{SurfaceID: "spc-1/left/git.log", Section: "git.log", Sidebar: "left", Plugin: "git", Title: "Log", Visible: true},
	}
	if got := workbench.SidebarSeats(frame); !reflect.DeepEqual(got, want) {
		t.Fatalf("seats %+v, want %+v", got, want)
	}
	frame.Layout, frame.Tab = "tabs", "git.log"
	frame.Sections[0].Folded = false
	if got := workbench.SidebarSeats(frame); got[0].Visible || !got[1].Visible {
		t.Fatalf("a tabs set shows only the selected section: %+v", got)
	}
}

func TestATabsSidebarShowsTheSelectedSection(t *testing.T) {
	var calls []call
	var bodies []string
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	binder := recorder(t, &calls, sidebarCommands...)
	tt := ui.NewTester(func(c *ui.Context) {
		bodies = bodies[:0]
		workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(_ *ui.Context, seat workbench.SidebarSeat) {
			if seat.Visible {
				bodies = append(bodies, seat.Section)
			}
		})
	}, 240, 400)
	element(t, tt, "core.sidebar.tabs", "left")
	if !slices.Equal(bodies, []string{"fieldprobe.tree"}) {
		t.Fatalf("drawn bodies %q", bodies)
	}
	press(t, tt, "core.sidebar.section.tab", "left/git.log")
	want := []call{{"core.sidebar.section.select", map[string]any{"sidebar": "left", "section": "git.log"}}}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("commands %+v, want %+v", calls, want)
	}
}

// A section with an integer height leaves room in a tabs set, and the head stays in the top row of the sidebar.
func TestTheHeadOfATabsSidebarStaysInTheTopRow(t *testing.T) {
	var calls []call
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	tt := drawSidebar(&frame, recorder(t, &calls, sidebarCommands...))
	head := element(t, tt, "core.sidebar.head", "left")
	if head.Bounds.Y < 0 || head.Bounds.Y+head.Bounds.H > headRow(t) {
		t.Fatalf("the head is at %v to %v, want inside the top row of %v", head.Bounds.Y, head.Bounds.Y+head.Bounds.H, headRow(t))
	}
}

// The selected tab differs in its text and its rail mark, and keeps the background of the sidebar.
// The selected tab takes the look of the selected segment of the design: its background is the accent at the chip mix, and no rail mark
// stands under it (settings-36 11, .c-seg-b.on). The same tab unselected keeps the plain background.
func TestTheSelectedTabTakesTheSegmentLookWithoutARailMark(t *testing.T) {
	var calls []call
	frame := listFrame()
	frame.Layout, frame.Tab, frame.Rail = "tabs", "fieldprobe.tree", ui.Hex("#7279ff")
	tt := drawSidebar(&frame, recorder(t, &calls, sidebarCommands...))
	tab := element(t, tt, "core.sidebar.section.tab", "left/fieldprobe.tree").Bounds
	rgb := func(image interface{ At(int, int) color.Color }, x, y float32) [3]uint32 {
		r, g, b, _ := image.At(int(x), int(y)).RGBA()
		return [3]uint32{r >> 8, g >> 8, b >> 8}
	}
	selected := rgb(tt.Image(), tab.X+tab.W/2, tab.Y+tab.H/2)
	bottom := rgb(tt.Image(), tab.X+tab.W/2, tab.Y+tab.H-2)
	if bottom == [3]uint32{0x72, 0x79, 0xff} {
		t.Fatalf("the selected tab has the rail mark %x under it", bottom)
	}
	frame.Tab = ""
	plain := drawSidebar(&frame, recorder(t, &calls, sidebarCommands...))
	unselected := rgb(plain.Image(), tab.X+tab.W/2, tab.Y+tab.H/2)
	if selected == unselected {
		t.Fatalf("the selected tab has the plain background %x", selected)
	}
}

// dragDivider presses the divider above the section, moves it up by 20 and by 400 points with a frame after each move and releases it.
func dragDivider(t *testing.T, frame workbench.SidebarFrame, section string) []call {
	t.Helper()
	var calls []call
	tt := drawSidebar(&frame, recorder(t, &calls, sidebarCommands...))
	divider := element(t, tt, "core.sidebar.section.divider", "left/"+section)
	x, y := divider.Bounds.X+divider.Bounds.W/2, divider.Bounds.Y+divider.Bounds.H/2
	tt.Press(x, y)
	tt.Move(x, y-20)
	tt.Frame()
	tt.Move(x, y-400)
	tt.Frame()
	tt.Release(x, y-400)
	return calls
}

func listOf(sections ...workbench.SidebarSection) workbench.SidebarFrame {
	return workbench.SidebarFrame{
		Sidebar: "left", Space: "spc-1", Layout: "list", Set: "set-1", Orientation: "vertical", Side: "left", Status: "s", Sections: sections,
	}
}

func sized(heights map[string]float64) call {
	value := map[string]any{}
	for id, height := range heights {
		value[id] = height
	}
	return call{"core.sidebar.section.size", map[string]any{"sidebar": "left", "heights": value}}
}

func TestDraggingADividerChangesOnlyTheTwoSectionsBesideIt(t *testing.T) {
	calls := dragDivider(t, listOf(
		workbench.SidebarSection{ID: "a", Name: "A", Plugin: "p", Fill: true},
		workbench.SidebarSection{ID: "b", Name: "B", Plugin: "p", Height: 100},
		workbench.SidebarSection{ID: "c", Name: "C", Plugin: "p", Height: 100},
	), "c")
	want := []call{sized(map[string]float64{"b": 80, "c": 120}), sized(map[string]float64{"b": 32, "c": 168})}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("commands %+v, want %+v", calls, want)
	}
}

func TestDraggingADividerBetweenTwoSectionsWithoutAFillSectionSizesBoth(t *testing.T) {
	calls := dragDivider(t, listOf(
		workbench.SidebarSection{ID: "a", Name: "A", Plugin: "p", Height: 100},
		workbench.SidebarSection{ID: "b", Name: "B", Plugin: "p", Height: 100},
	), "b")
	want := []call{sized(map[string]float64{"a": 80, "b": 120}), sized(map[string]float64{"a": 32, "b": 168})}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("commands %+v, want %+v", calls, want)
	}
}

func TestAFillSectionBesideADividerTakesTheChangeWhenNoOtherSectionFills(t *testing.T) {
	calls := dragDivider(t, listOf(
		workbench.SidebarSection{ID: "a", Name: "A", Plugin: "p", Fill: true},
		workbench.SidebarSection{ID: "b", Name: "B", Plugin: "p", Height: 100},
	), "b")
	if len(calls) != 2 || !reflect.DeepEqual(calls[0], sized(map[string]float64{"b": 120})) {
		t.Fatalf("commands %+v, want the height of b alone, 120 first", calls)
	}
}

func TestAWindowSidebarEndsInItsStatusLineAndFoldControl(t *testing.T) {
	var calls []call
	frame := listFrame()
	// The shell writes the scope of the applied value of the side, which is common while no project overrides it.
	frame.Scope = "common"
	tt := drawSidebar(&frame, recorder(t, &calls, append([]string{"core.settings.change"}, sidebarCommands...)...))
	if status := element(t, tt, "core.sidebar.head", "left"); status.Label != "왼쪽 창 사이드바" {
		t.Fatalf("the status line says %q", status.Label)
	}
	// The fold shows while the pointer is over the sidebar, so the pointer stands on the status line before the press.
	hoverStatus(t, tt, "left")
	press(t, tt, "core.sidebar.fold", "left")
	want := []call{{"core.settings.change", map[string]any{"key": "left", "value": false, "scope": "common"}}}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("commands %+v, want %+v", calls, want)
	}
}

// A section shorter than the set leaves the head in the top row of the sidebar.
func TestTheHeadStaysInTheTopRowOfASidebarWithShortTabs(t *testing.T) {
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", frame.Sections[0].ID
	frame.Sections[0].Fill, frame.Sections[0].Height = false, 40
	frame.Sections[0].Size = nil
	tt := drawSidebar(&frame, recorder(t, new([]call), sidebarCommands...))
	head := element(t, tt, "core.sidebar.head", "left")
	if head.Bounds.Y < 0 || head.Bounds.Y+head.Bounds.H > headRow(t) {
		t.Fatalf("the head is %+v, want inside the top row of %v", head.Bounds, headRow(t))
	}
}

func TestACardSidebarEndsInItsOwnStatusLine(t *testing.T) {
	frame := listFrame()
	frame.Sidebar, frame.Side, frame.Status = "card-1:left", "", "왼쪽 사이드바 · Files"
	tt := drawSidebar(&frame, recorder(t, new([]call), sidebarCommands...))
	if status := element(t, tt, "core.card.sidebar.status", "card-1:left"); status.Label != "왼쪽 사이드바 · Files" {
		t.Fatalf("the status line says %q", status.Label)
	}
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.fold", ""); ok {
		t.Fatal("a card sidebar has the fold control of a window sidebar")
	}
}

func TestTheElementsOfTwoSidebarsAreToldApart(t *testing.T) {
	first, second := listFrame(), listFrame()
	second.Sidebar, second.Side = "right", "right"
	binder := recorder(t, new([]call), sidebarCommands...)
	tt := ui.NewTester(func(c *ui.Context) {
		ui.Row(c).Children(func() {
			for _, frame := range []*workbench.SidebarFrame{&first, &second} {
				workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, *frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
			}
		})
	}, 480, 400)
	element(t, tt, "core.sidebar", "right")
	element(t, tt, "core.sidebar.section", "right/git.log")
	element(t, tt, "core.sidebar.fold", "right")
}

func TestTheSeatOfASectionIsItsBody(t *testing.T) {
	frame := listFrame()
	tt := drawSidebar(&frame, recorder(t, new([]call), sidebarCommands...))
	seat := func(id string) ui.ElementNode {
		t.Helper()
		var find func(nodes []ui.ElementNode) (ui.ElementNode, bool)
		find = func(nodes []ui.ElementNode) (ui.ElementNode, bool) {
			for _, node := range nodes {
				if node.Key == id {
					return node, true
				}
				if found, ok := find(node.Children); ok {
					return found, true
				}
			}
			return ui.ElementNode{}, false
		}
		node, ok := find(tt.ElementTree())
		if !ok {
			t.Fatalf("no seat %s", id)
		}
		return node
	}
	first, second := seat("spc-1/left/fieldprobe.tree").Bounds, seat("spc-1/left/git.log").Bounds
	// The body of a section starts below the head row of the window sidebar (foot-h) and the 32-point header of the section (head-h).
	head := headRow(t)
	if first.Y != head+32 || first.H != 100 || first.W != 240 {
		t.Fatalf("the seat of the first section is %+v", first)
	}
	// The fill section ends above the status row at the bottom of the window sidebar (foot-h) of the 400-point frame.
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	footer, ok := declared.Metric("foot-h")
	if !ok {
		t.Fatal("the chrome metric foot-h is not declared")
	}
	if second.Y != head+164 || second.H != float32(400)-float32(footer)-(head+164) {
		t.Fatalf("the seat of the fill section is %+v", second)
	}
}

// seatNode is the element of the frame whose key is the surface id of a seat.
func seatNode(nodes []ui.ElementNode, id string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Key == id {
			return node, true
		}
		if found, ok := seatNode(node.Children, id); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// The seat of a section names the place of its body, which the insets of a set move, so the native view of the section stands on
// the body that the frame draws.
func TestASeatStandsOnItsBodyInsideTheInsetsOfTheSet(t *testing.T) {
	for _, orientation := range []string{"vertical", "horizontal"} {
		frame := listFrame()
		frame.Orientation = orientation
		frame.SetInsets.Left, frame.SetInsets.Top = 7, 7
		binder := recorder(t, new([]call), sidebarCommands...)
		places := map[string][2]float64{}
		tt := ui.NewTester(func(c *ui.Context) {
			workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(_ *ui.Context, seat workbench.SidebarSeat) {
				if seat.Visible {
					places[seat.SurfaceID] = [2]float64{seat.Box.X, seat.Box.Y}
				}
			})
		}, 240, 400)
		if len(places) != len(frame.Sections) {
			t.Fatalf("%s: the seats %v", orientation, places)
		}
		for id, place := range places {
			body, ok := seatNode(tt.ElementTree(), id)
			if !ok {
				t.Fatalf("%s: no body of %s", orientation, id)
			}
			if float32(place[0]) != body.Bounds.X || float32(place[1]) != body.Bounds.Y {
				t.Fatalf("%s: the seat of %s stands at %v and its body at %+v", orientation, id, place, body.Bounds)
			}
		}
	}
}

// A folded side keeps its set as the page keeps it under display:none: each section stays an element without a place, so the
// section elements of the sidebars follow the order of their sections, and every section keeps its seat without a body.
func TestAFoldedSidebarKeepsItsSectionsWithoutAPlace(t *testing.T) {
	for _, set := range []string{"list", "tabs"} {
		frame := listFrame()
		frame.Layout = set
		if set == "tabs" {
			frame.Tab = "fieldprobe.tree"
		}
		binder := recorder(t, new([]call), sidebarCommands...)
		seats := map[string]bool{}
		tt := ui.NewTester(func(c *ui.Context) {
			workbench.HideSidebar(c, binder, frame, func(_ *ui.Context, seat workbench.SidebarSeat) {
				seats[seat.SurfaceID] = seat.Visible
			})
		}, 240, 400)
		element(t, tt, "core.sidebar", "left")
		for _, section := range frame.Sections {
			node := element(t, tt, "core.sidebar.section", "left/"+section.ID)
			if node.Bounds.W != 0 || node.Bounds.H != 0 {
				t.Fatalf("%s: the folded section %s has the place %+v", set, section.ID, node.Bounds)
			}
			if visible, ok := seats["spc-1/left/"+section.ID]; !ok || visible {
				t.Fatalf("%s: the folded section %s keeps no hidden seat: %v", set, section.ID, seats)
			}
		}
	}
}

// The section of an unselected tab stays an element without a place, as the page keeps it under display:none.
func TestTheSectionOfAnUnselectedTabStaysWithoutAPlace(t *testing.T) {
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	binder := recorder(t, new([]call), sidebarCommands...)
	tt := ui.NewTester(func(c *ui.Context) {
		workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
	}, 240, 400)
	if shown := element(t, tt, "core.sidebar.section", "left/fieldprobe.tree").Bounds; shown.W == 0 || shown.H == 0 {
		t.Fatalf("the selected section has no place: %+v", shown)
	}
	if unselected := element(t, tt, "core.sidebar.section", "left/git.log").Bounds; unselected.W != 0 || unselected.H != 0 {
		t.Fatalf("the unselected section has the place %+v", unselected)
	}
}

// dividers are the elements of the divider name in the frame, in tree order.
func dividers(nodes []ui.ElementNode) []ui.ElementNode {
	var found []ui.ElementNode
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == "core.sidebar.section.divider" {
			found = append(found, node)
		}
		found = append(found, dividers(node.Children)...)
	}
	return found
}

// A list has a divider before each section after the first, as the page draws it: only a divider of a vertical list between two
// open sections has a place, and the others stay without one, as the page hides them.
func TestAListHasADividerBeforeEachSectionAfterTheFirst(t *testing.T) {
	for _, shape := range []struct {
		name        string
		orientation string
		folded      int
		placed      []bool
	}{
		{"vertical open", "vertical", -1, []bool{true, true}},
		{"vertical second folded", "vertical", 1, []bool{false, false}},
		{"horizontal", "horizontal", -1, []bool{false, false}},
	} {
		frame := listFrame()
		frame.Orientation = shape.orientation
		frame.Sections = append(frame.Sections, workbench.SidebarSection{ID: "fieldprobe.outline", Name: "Outline", Plugin: "fieldprobe", Height: 60})
		if shape.folded >= 0 {
			frame.Sections[shape.folded].Folded = true
		}
		binder := recorder(t, new([]call), sidebarCommands...)
		tt := ui.NewTester(func(c *ui.Context) {
			workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
		}, 240, 400)
		found := dividers(tt.ElementTree())
		if len(found) != len(frame.Sections)-1 {
			t.Fatalf("%s: %d dividers for %d sections", shape.name, len(found), len(frame.Sections))
		}
		for i, divider := range found {
			want := "left/" + frame.Sections[i+1].ID
			if item := divider.Key.(workbench.Exposed).Item; item != want {
				t.Fatalf("%s: divider %d is %s, want %s", shape.name, i, item, want)
			}
			if placed := divider.Bounds.W > 0 && divider.Bounds.H > 0; placed != shape.placed[i] {
				t.Fatalf("%s: divider %s has the place %+v", shape.name, want, divider.Bounds)
			}
		}
	}
}

// bandColor is the color of a band with share of the text color over body.
func bandColor(body color.RGBA, text ui.Color, share float32) color.RGBA {
	mix := func(from, to uint8) uint8 { return uint8(float32(from)*(1-share) + float32(to)*share + 0.5) }
	return color.RGBA{mix(body.R, text.R), mix(body.G, text.G), mix(body.B, text.B), 255}
}

func near(a, b color.RGBA) bool {
	off := func(x, y uint8) bool { return int(x)+1 < int(y) || int(y)+1 < int(x) }
	return !off(a.R, b.R) && !off(a.G, b.G) && !off(a.B, b.B)
}

// The head of a section and the tab row of a set are a band of the text color over the card, and a pointer over them strengthens it.
func TestASectionHeadIsABandOverTheCard(t *testing.T) {
	for name, layout := range map[string]string{"core.sidebar.section.header": "list", "core.sidebar.tabs": "tabs"} {
		t.Run(layout, func(t *testing.T) {
			var calls []call
			var text ui.Color
			frame := listFrame()
			frame.Layout, frame.Tab = layout, "fieldprobe.tree"
			binder := recorder(t, &calls, sidebarCommands...)
			tt := ui.NewTester(func(c *ui.Context) {
				text = c.Theme().Text
				ui.Box(c).Size(240, 400).Background(ui.RGB(0xff, 0xff, 0xff)).Children(func() {
					workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
				})
			}, 240, 400)
			item := "left"
			if layout == "list" {
				item = "left/fieldprobe.tree"
			}
			box := element(t, tt, name, item).Bounds
			scale := float32(tt.Image().Bounds().Dx()) / 240
			x, y := int((box.X+box.W-4)*scale), int((box.Y+box.H/2)*scale)
			body := color.RGBA{0xff, 0xff, 0xff, 255}
			if got, want := tt.Image().RGBAAt(x, y), bandColor(body, text, sidebarMetrics.SectionHeadMix); !near(got, want) {
				t.Fatalf("the band is %v, want %v", got, want)
			}
			if layout != "list" {
				return
			}
			tt.Move(box.X+box.W-4, box.Y+box.H/2)
			tt.Frame()
			if got, want := tt.Image().RGBAAt(x, y), bandColor(body, text, sidebarMetrics.SectionHeadHoverMix); !near(got, want) {
				t.Fatalf("the band under the pointer is %v, want %v", got, want)
			}
		})
	}
}

// The fold control of a status line is a stroke icon in the muted color, and in the text color on a band under the pointer.
func TestTheFoldOfAStatusLineIsAMutedStrokeIcon(t *testing.T) {
	var calls []call
	var theme *ui.Theme
	frame := listFrame()
	frame.Side = "left"
	binder := recorder(t, &calls, sidebarCommands...)
	body := color.RGBA{0xff, 0xff, 0xff, 255}
	tt := ui.NewTester(func(c *ui.Context) {
		theme = c.Theme()
		ui.Box(c).Size(240, 400).Background(ui.RGB(body.R, body.G, body.B)).Children(func() {
			workbench.DrawSidebar(c, binder, &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
		})
	}, 240, 400)
	hoverStatus(t, tt, "left")
	box := element(t, tt, "core.sidebar.fold", "left").Bounds
	scale := float32(tt.Image().Bounds().Dx()) / 240
	distance := func(a color.RGBA, b ui.Color) int {
		abs := func(x int) int {
			if x < 0 {
				return -x
			}
			return x
		}
		return abs(int(a.R)-int(b.R)) + abs(int(a.G)-int(b.G)) + abs(int(a.B)-int(b.B))
	}
	// ink is the pixel of the control farthest from the corner of the control.
	ink := func() (color.RGBA, color.RGBA) {
		image := tt.Image()
		corner := image.RGBAAt(int((box.X+box.W/2)*scale), int((box.Y+1)*scale))
		far, best := corner, -1
		for y := int(box.Y * scale); y < int((box.Y+box.H)*scale); y++ {
			for x := int(box.X * scale); x < int((box.X+box.W)*scale); x++ {
				at := image.RGBAAt(x, y)
				if d := distance(at, ui.RGB(corner.R, corner.G, corner.B)); d > best {
					far, best = at, d
				}
			}
		}
		return far, corner
	}
	at, around := ink()
	if around != body {
		t.Fatalf("the control has a background of its own without the pointer: %v", around)
	}
	// The stroke is thinner than a pixel of the test, so the ink is a share of the color over the white body: it cannot pass the color.
	if at.R < theme.TextMuted.R {
		t.Fatalf("the icon is %v, darker than the muted color %v", at, theme.TextMuted)
	}
	tt.Move(box.X+box.W/2, box.Y+box.H/2)
	tt.Frame()
	at, around = ink()
	if around == body {
		t.Fatal("the control has no band under the pointer")
	}
	if at.R >= theme.TextMuted.R {
		t.Fatalf("the icon under the pointer is %v, no darker than the muted color %v", at, theme.TextMuted)
	}
}

// hoverStatus moves the pointer over the status line of the sidebar of side and draws the frame, as a pointer over the sidebar does.
func hoverStatus(t *testing.T, tt *ui.Tester, side string) {
	t.Helper()
	status := element(t, tt, "core.sidebar.head", side).Bounds
	tt.Move(status.X+status.W/2, status.Y+status.H/2)
	tt.Frame()
}

// A tabs frame whose Order omits a loaded section breaks the invariant of fill, which lists every section of the set in Order, so the
// draw fails with the name of the section instead of drawing no tab for it.
func TestATabsFrameWhoseOrderOmitsASectionFails(t *testing.T) {
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	frame.Order = []string{"fieldprobe.tree"}
	var failure any
	func() {
		defer func() { failure = recover() }()
		tt := ui.NewTester(func(c *ui.Context) {
			workbench.DrawSidebar(c, recorder(t, new([]call), sidebarCommands...), &workbench.SectionDrag{}, frame, sidebarMetrics, 240, 400, func(*ui.Context, workbench.SidebarSeat) {})
		}, 240, 400)
		tt.Frame()
	}()
	if failure == nil || !strings.Contains(fmt.Sprint(failure), "git.log is not in Order") {
		t.Fatalf("the draw failed with %v, want the section named as missing from Order", failure)
	}
}
