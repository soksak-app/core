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

var sidebarMetrics = workbench.SidebarMetrics{TabWeight: 400, TabWeightOn: 600, TabLine: 1.5, SectionHeadFont: "system-ui", SectionHeadLine: 1.45, StatusPad: 8, BorderWidth: 1, StatusText: 10, ChipOnMix: 0.22, HeadH: 28, SidebarHeadGap: 6, FootH: 22, SectionMinH: 32, SectionCapH: 24,
	TabsMb: 6, TabText: 10.5, TabPadY: 1, TabPadX: 6, TabRadius: 4, TabGap: 4, TabMissOpacity: 0.5, TabRingMix: 0.5, TabFont: "monospace", TabBg: ui.RGB(0x21, 0x23, 0x31)}

func pixels(v int) *int { return &v }

func listFrame() workbench.SidebarFrame {
	return workbench.SidebarFrame{
		Sidebar: "left", Space: "spc-1", Layout: "list", Set: "set-1", Orientation: "vertical", Side: "left",
		Label: "왼쪽 창 사이드바",
		// Order is the section ids of the set in set order, as fill of the sidebars sets it.
		Order: []string{"fieldprobe.tree", "git.log"},
		Sections: []workbench.SidebarSection{
			{ID: "fieldprobe.tree", Name: "Files", Plugin: "fieldprobe", Height: 100, Caption: true},
			{ID: "git.log", Name: "Log", Plugin: "git", Fill: true, Caption: true},
		},
	}
}

func drawSidebar(t testing.TB, frame *workbench.SidebarFrame, binder *workbench.Binder) *ui.Tester {
	t.Helper()
	return drawSidebarWith(t, frame, sidebarMetrics, binder)
}

// captionLook is the size, the weight and the color of the name of a section in its caption, the generated sidebarSectionName at the
// base text size of the tests: the steps size-caption and weight-strong of the scale and fg3 of the default palette.
func captionLook(t testing.TB) (float32, int, ui.Color) {
	t.Helper()
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	base, ok := declared.Metric("text-base")
	if !ok {
		t.Fatal("the chrome metric text-base is not declared")
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	steps := declared.Scale.Steps(base, 10)
	return float32(steps["size-caption"]), int(steps["weight-strong"]), palette.Fg3
}

// drawShell is a shell that is made and not started: the shell draws a sidebar, as the window draws it.
func drawShell(t testing.TB) *workbench.Shell {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	f, err := madeShell(t, &storedHost{}, declared)
	if err != nil {
		t.Fatal(err)
	}
	return f.shell
}

// drawSidebarWith draws the frame with metrics.
func drawSidebarWith(t testing.TB, frame *workbench.SidebarFrame, metrics workbench.SidebarMetrics, binder *workbench.Binder) *ui.Tester {
	t.Helper()
	shell := drawShell(t)
	return ui.NewTester(func(c *ui.Context) {
		frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
			shell.DrawSidebar(c, binder, *frame, metrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
		})
	}, 240, 400)
}

func TestTheHeightsOfTheSectionsOfAList(t *testing.T) {
	cases := []struct {
		name     string
		sections []workbench.SidebarSection
		room     float32
		want     []float32
	}{
		{"an integer height is the height of the open section", []workbench.SidebarSection{{ID: "a", Height: 100, Caption: true}}, 400, []float32{100}},
		// Each section has a caption of 6 + 16 + 2 = 24 points (u-3 above, line-loose-caption of 10.5 x 1.5 = 15.75 rounded to the whole
		// point, u-1 below, as the scale and the design .sb-sec give) and each fill section a body of at least 32 points (section-min-h):
		// fill = (400 - 3 x 24 - 100) / 2 = 114.
		{"fill sections share the height that the others leave", []workbench.SidebarSection{{ID: "a", Height: 100, Caption: true}, {ID: "b", Fill: true, Caption: true}, {ID: "c", Fill: true, Caption: true}}, 400, []float32{100, 114, 114}},
		{"an integer height gives way and a fill section keeps its minimum", []workbench.SidebarSection{{ID: "a", Height: 300, Caption: true}, {ID: "b", Fill: true, Caption: true}}, 200, []float32{120, 32}},
		{"an integer section gives way without a fill section", []workbench.SidebarSection{{ID: "a", Height: 100, Caption: true}, {ID: "b", Height: 100, Caption: true}}, 100, []float32{26, 26}},
		// A section without caption takes no caption height: fill = (400 - 100) / 2 = 150.
		{"sections without caption share the whole room", []workbench.SidebarSection{{ID: "a", Height: 100}, {ID: "b", Fill: true}, {ID: "c", Fill: true}}, 400, []float32{100, 150, 150}},
		// over = 300 + 32 - 200 = 132, so the integer section scales by 1 - 132/300 and the fill section keeps 32 points without a caption.
		{"a fill section without caption keeps only the minimum", []workbench.SidebarSection{{ID: "a", Height: 300}, {ID: "b", Fill: true}}, 200, []float32{168, 32}},
		// Only the declared caption counts: fill = (100 - 24) / 2 = 38.
		{"only a declared caption takes room", []workbench.SidebarSection{{ID: "a", Fill: true, Caption: true}, {ID: "b", Fill: true}}, 100, []float32{38, 38}},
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

func TestTheSeatsOfASidebarNameEverySectionWithItsVisibility(t *testing.T) {
	frame := listFrame()
	want := []workbench.SidebarSeat{
		{SurfaceID: "spc-1/left/fieldprobe.tree", Section: "fieldprobe.tree", Sidebar: "left", Plugin: "fieldprobe", Title: "Files", Visible: true},
		{SurfaceID: "spc-1/left/git.log", Section: "git.log", Sidebar: "left", Plugin: "git", Title: "Log", Visible: true},
	}
	if got := workbench.SidebarSeats(frame); !reflect.DeepEqual(got, want) {
		t.Fatalf("seats %+v, want %+v", got, want)
	}
	frame.Layout, frame.Tab = "tabs", "git.log"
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
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		bodies = bodies[:0]
		frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
			shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(_ *ui.Context, seat workbench.SidebarSeat) {
				if seat.Visible {
					bodies = append(bodies, seat.Section)
				}
			})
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
	tt := drawSidebar(t, &frame, recorder(t, &calls, sidebarCommands...))
	head := element(t, tt, "core.sidebar.head", "left")
	if head.Bounds.Y < 0 || head.Bounds.Y+head.Bounds.H > sidebarHeadBand(t) {
		t.Fatalf("the head is at %v to %v, want inside the top row of %v", head.Bounds.Y, head.Bounds.Y+head.Bounds.H, sidebarHeadBand(t))
	}
}

// The selected tab differs in its text and its rail mark, and keeps the background of the sidebar.
// The selected tab takes the look of the selected segment of the design: its background is the accent at the chip mix, and no rail mark
// stands under it (docs/design/settings-projects-plugins.html, .c-seg-b.on). The same tab unselected keeps the plain background.
func TestTheSelectedTabTakesTheSegmentLookWithoutARailMark(t *testing.T) {
	var calls []call
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	metrics := sidebarMetrics
	metrics.Rail = ui.Hex("#7279ff")
	tt := drawSidebarWith(t, &frame, metrics, recorder(t, &calls, sidebarCommands...))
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
	plain := drawSidebarWith(t, &frame, metrics, recorder(t, &calls, sidebarCommands...))
	unselected := rgb(plain.Image(), tab.X+tab.W/2, tab.Y+tab.H/2)
	if selected == unselected {
		t.Fatalf("the selected tab has the plain background %x", selected)
	}
}

// dragDivider presses the divider above the section, moves it up by 20 and by 400 points with a frame after each move and releases it.
func dragDivider(t *testing.T, frame workbench.SidebarFrame, section string) []call {
	t.Helper()
	var calls []call
	tt := drawSidebar(t, &frame, recorder(t, &calls, sidebarCommands...))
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

func TestAWindowSidebarEndsInItsStatusLineAndFoldControl(t *testing.T) {
	var calls []call
	frame := listFrame()
	// The shell writes the scope of the applied value of the side, which is common while no project overrides it.
	frame.Scope = "common"
	tt := drawSidebar(t, &frame, recorder(t, &calls, append([]string{"core.settings.change"}, sidebarCommands...)...))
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
	tt := drawSidebar(t, &frame, recorder(t, new([]call), sidebarCommands...))
	head := element(t, tt, "core.sidebar.head", "left")
	if head.Bounds.Y < 0 || head.Bounds.Y+head.Bounds.H > sidebarHeadBand(t) {
		t.Fatalf("the head is %+v, want inside the top row of %v", head.Bounds, sidebarHeadBand(t))
	}
}

// A card sidebar ends in its set: it draws no status line and no head row (docs/spec/example-model.md#example-model).
func TestACardSidebarEndsInItsSet(t *testing.T) {
	frame := listFrame()
	frame.Sidebar, frame.Side = "card-1:left", ""
	tt := drawSidebar(t, &frame, recorder(t, new([]call), sidebarCommands...))
	if _, ok := keyed(tt.ElementTree(), "core.card.sidebar.status", "card-1:left"); ok {
		t.Fatal("a card sidebar draws a status line")
	}
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.fold", ""); ok {
		t.Fatal("a card sidebar has the fold control of a window sidebar")
	}
}

func TestTheElementsOfTwoSidebarsAreToldApart(t *testing.T) {
	first, second := listFrame(), listFrame()
	second.Sidebar, second.Side = "right", "right"
	binder := recorder(t, new([]call), sidebarCommands...)
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		ui.Row(c).Children(func() {
			for _, frame := range []*workbench.SidebarFrame{&first, &second} {
				frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
					shell.DrawSidebar(c, binder, *frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
				})
			}
		})
	}, 480, 400)
	element(t, tt, "core.sidebar", "right")
	element(t, tt, "core.sidebar.section", "right/git.log")
	element(t, tt, "core.sidebar.fold", "right")
}

func TestTheSeatOfASectionIsItsBody(t *testing.T) {
	frame := listFrame()
	tt := drawSidebar(t, &frame, recorder(t, new([]call), sidebarCommands...))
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
	// The body of a section starts below the head band of the window sidebar (head-h, the head of a card) and the caption of the section (.sb-sec).
	head, sectionHead := sidebarHeadBand(t), sectionCaption(t)
	if first.Y != head+sectionHead || first.H != 100 || first.W != 240 {
		t.Fatalf("the seat of the first section is %+v", first)
	}
	// The fill section starts below the first section (a caption and its 100-point body) and the caption of the second section, and ends
	// at the bottom edge of the 400-point frame, as a window sidebar has no status line.
	secondTop := head + 2*sectionHead + 100
	if second.Y != secondTop || second.H != float32(400)-secondTop {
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
	for _, orientation := range []string{"vertical", "horizontal", "tabs"} {
		frame := listFrame()
		frame.Orientation = orientation
		if orientation == "tabs" {
			frame.Orientation, frame.Layout, frame.Tab = "vertical", "tabs", "fieldprobe.tree"
		}
		// A card sidebar on the right side keeps the divider free on the left edge of its set, the holder margin of sidebarSet.
		frame.Side, frame.CardSide = "", "right"
		binder := recorder(t, new([]call), sidebarCommands...)
		places := map[string][2]float64{}
		shell := drawShell(t)
		tt := ui.NewTester(func(c *ui.Context) {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(_ *ui.Context, seat workbench.SidebarSeat) {
					if seat.Visible {
						places[seat.SurfaceID] = [2]float64{seat.Box.X, seat.Box.Y}
					}
				})
			})
		}, 240, 400)
		if want := len(frame.Sections); len(places) != want && !(frame.Layout == "tabs" && len(places) == 1) {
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
// The section of an unselected tab stays an element without a place, as the page keeps it under display:none.
func TestTheSectionOfAnUnselectedTabStaysWithoutAPlace(t *testing.T) {
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	binder := recorder(t, new([]call), sidebarCommands...)
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
			shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
		})
	}, 240, 400)
	if shown := element(t, tt, "core.sidebar.section", "left/fieldprobe.tree").Bounds; shown.W == 0 || shown.H == 0 {
		t.Fatalf("the selected section has no place: %+v", shown)
	}
	if unselected := element(t, tt, "core.sidebar.section", "left/git.log").Bounds; unselected.W != 0 || unselected.H != 0 {
		t.Fatalf("the unselected section has the place %+v", unselected)
	}
}

// A section seat is placed using the final box after layout, including after a window resize.
func TestTheSeatBoxOfAResizedWindowIsTheLaidOutSeatOfItsFrame(t *testing.T) {
	const id = "spc-1/left/fieldprobe.tree"
	metrics := sidebarMetrics
	metrics.TabGap = 9
	shell := drawShell(t)
	for width := float32(30); width <= 320; width++ {
		frame := listFrame()
		frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
		frame.Sections = append(frame.Sections, workbench.SidebarSection{ID: "third.long", Name: "Some longer section name", Plugin: "third", Height: 50, Caption: true})
		frame.Order = append(frame.Order, "third.long")
		binder := recorder(t, new([]call), sidebarCommands...)
		tt := ui.NewTester(func(c *ui.Context) {
			shell.DrawSidebar(c, binder, frame, metrics, width, 400, true, func(c *ui.Context, seat workbench.SidebarSeat) {
				shell.DrawSectionSeat(c, seat)
			})
		}, int(width), 400)
		box, ok := shell.SeatBox(id)
		if !ok {
			t.Fatalf("width %v: the frame records no seat of %s", width, id)
		}
		body, ok := seatNode(tt.ElementTree(), id)
		if !ok {
			t.Fatalf("width %v: no element of the seat %s", width, id)
		}
		if math.Abs(box.X-float64(body.Bounds.X)) > 0.5 || math.Abs(box.Y-float64(body.Bounds.Y)) > 0.5 ||
			math.Abs(box.W-float64(body.Bounds.W)) > 0.5 || math.Abs(box.H-float64(body.Bounds.H)) > 0.5 {
			t.Fatalf("width %v: the seat box of the frame is %+v and the laid-out seat is %+v", width, box, body.Bounds)
		}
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
func near(a, b color.RGBA) bool {
	off := func(x, y uint8) bool { return int(x)+1 < int(y) || int(y)+1 < int(x) }
	return !off(a.R, b.R) && !off(a.G, b.G) && !off(a.B, b.B)
}

// The caption of a section in a list set is the design text line .sb-sec (docs/design/settings-projects-plugins.html): no band and no rule, so the card shows
// through it, and it is the generated sidebarSectionHeader: the padding u-3 above, one loose line line-loose-caption and the padding u-1
// below, 6 + 16 + 2 = 24 points at the base size 13.
func TestTheSectionCaptionIsATextLineWithoutABand(t *testing.T) {
	var calls []call
	frame := listFrame()
	binder := recorder(t, &calls, sidebarCommands...)
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		ui.Box(c).Size(240, 400).Background(ui.RGB(0xff, 0xff, 0xff)).Children(func() {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
			})
		})
	}, 240, 400)
	box := element(t, tt, "core.sidebar.section.header", "left/fieldprobe.tree").Bounds
	if math.Abs(float64(box.H-24)) > 0.01 {
		t.Errorf("the caption is %v points high, want u-3 + line-loose-caption + u-1 = 6 + 16 + 2 = 24", box.H)
	}
	scale := float32(tt.Image().Bounds().Dx()) / 240
	body := color.RGBA{0xff, 0xff, 0xff, 255}
	for _, y := range []float32{box.Y + 2, box.Y + box.H - 0.5} {
		if got := tt.Image().RGBAAt(int((box.X+box.W-4)*scale), int(y*scale)); !near(got, body) {
			t.Errorf("the caption draws %v at y %v, want the card %v (no band and no rule)", got, y, body)
		}
	}
}

// The tab row of a set is a band of the text color over the card.
// The tabs of a tabs set are chips in a row that wraps, as the design .sb-tabs and .sb-tab of the page (docs/design/settings-projects-plugins.html): each chip is one
// line of its mono text between its vertical padding, on the chip background, the chips stand the tab gap apart, and the body of the
// selected section starts the tab margin below the last row of chips.
func TestATabsSetIsARowOfChipsAboveTheSeat(t *testing.T) {
	// The line of a chip is the line box of the page, 10.5 at 1.5 laid out on its whole points rounded down: 15 (docs/spec/settings.md).
	chip := float32(math.Floor(float64(sidebarMetrics.TabText*sidebarMetrics.TabLine)+1e-3)) + 2*sidebarMetrics.TabPadY
	for _, width := range []float32{240, 70} {
		var calls []call
		frame := listFrame()
		frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
		binder := recorder(t, &calls, sidebarCommands...)
		var seatY float64
		shell := drawShell(t)
		tt := ui.NewTester(func(c *ui.Context) {
			frameSidebar(c, width, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, width, 400, shown, func(_ *ui.Context, seat workbench.SidebarSeat) {
					if seat.Visible {
						seatY = seat.Box.Y
					}
				})
			})
		}, int(width), 400)
		strip := element(t, tt, "core.sidebar.tabs", "left").Bounds
		first := element(t, tt, "core.sidebar.section.tab", "left/fieldprobe.tree").Bounds
		second := element(t, tt, "core.sidebar.section.tab", "left/git.log").Bounds
		if first.H != chip || second.H != chip {
			t.Fatalf("width %v: the chips are %v and %v high, want %v", width, first.H, second.H, chip)
		}
		rows := float32(1)
		if second.Y > first.Y {
			rows = 2
			if second.Y != first.Y+chip+sidebarMetrics.TabGap || second.X != first.X {
				t.Fatalf("width %v: the wrapped chip is at %+v after %+v", width, second, first)
			}
		} else if second.X != first.X+first.W+sidebarMetrics.TabGap {
			t.Fatalf("width %v: the second chip is at %+v after %+v", width, second, first)
		}
		if width == 70 && rows != 2 {
			t.Fatalf("the chips of a 70-point set stay in one row: %+v and %+v", first, second)
		}
		height := rows*chip + (rows-1)*sidebarMetrics.TabGap
		if strip.H != height {
			t.Fatalf("width %v: the chip row is %v high, want %v", width, strip.H, height)
		}
		if want := float64(strip.Y + height + sidebarMetrics.TabsMb); seatY != want {
			t.Fatalf("width %v: the body of the selected section starts at %v, want %v", width, seatY, want)
		}
	}
}

// An unselected chip has the chip background, and the strip draws no band behind the chips.
func TestAnUnselectedTabIsAChipOnTheChipBackground(t *testing.T) {
	var calls []call
	frame := listFrame()
	frame.Layout, frame.Tab = "tabs", "fieldprobe.tree"
	binder := recorder(t, &calls, sidebarCommands...)
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		ui.Box(c).Size(240, 400).Background(ui.RGB(0xff, 0xff, 0xff)).Children(func() {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
			})
		})
	}, 240, 400)
	scale := float32(tt.Image().Bounds().Dx()) / 240
	tab := element(t, tt, "core.sidebar.section.tab", "left/git.log").Bounds
	if got := tt.Image().RGBAAt(int((tab.X+2)*scale), int((tab.Y+tab.H/2)*scale)); !near(got, color.RGBA{0x21, 0x23, 0x31, 255}) {
		t.Fatalf("the unselected chip is %v, want the chip background", got)
	}
	strip := element(t, tt, "core.sidebar.tabs", "left").Bounds
	if got := tt.Image().RGBAAt(int((strip.X+strip.W-2)*scale), int((strip.Y+strip.H/2)*scale)); !near(got, color.RGBA{0xff, 0xff, 0xff, 255}) {
		t.Fatalf("the strip right of the chips is %v, want the card behind it", got)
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
	shell := drawShell(t)
	tt := ui.NewTester(func(c *ui.Context) {
		theme = c.Theme()
		ui.Box(c).Size(240, 400).Background(ui.RGB(body.R, body.G, body.B)).Children(func() {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
			})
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
	// Under the pointer the generated sidebarFold draws its icon in fg of the workbench palette and its band in inset, so the ink
	// changes from the muted ink; the palette is that of the shell, not the theme of the ui context.
	muted := at
	at, around = ink()
	if around == body {
		t.Fatal("the control has no band under the pointer")
	}
	if at == muted {
		t.Fatalf("the icon under the pointer keeps the muted ink %v", at)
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
		shell := drawShell(t)
		tt := ui.NewTester(func(c *ui.Context) {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, recorder(t, new([]call), sidebarCommands...), frame, sidebarMetrics, 240, 400, shown, func(*ui.Context, workbench.SidebarSeat) {})
			})
		}, 240, 400)
		tt.Frame()
	}()
	if failure == nil || !strings.Contains(fmt.Sprint(failure), "git.log is not in Order") {
		t.Fatalf("the draw failed with %v, want the section named as missing from Order", failure)
	}
}

// A drawn window sidebar has no status line (docs/spec/external-sidebars.md#sidebar-head-and-edge), so its set takes the room below the
// head down to the bottom edge, as the page draws it.
func TestTheSetOfAWindowSidebarReachesTheBottomEdge(t *testing.T) {
	frame := listFrame()
	tt := drawSidebar(t, &frame, recorder(t, new([]call), sidebarCommands...))
	set := element(t, tt, "core.sidebar", "left")
	if bottom := set.Bounds.Y + set.Bounds.H; math.Abs(float64(bottom-400)) > 0.01 {
		t.Fatalf("the set of the window sidebar is %+v and ends at %v, want the bottom edge 400", set.Bounds, bottom)
	}
}

// The caption line of a section is the loose line step line-loose-caption of the scale, size-caption times 1.5 on the whole pixel, a
// half up: at the base size 13 the caption is u-3 + line-loose-caption + u-1 = 6 + 16 + 2 = 24 high and its
// name, 16 high, stands 6 below its top. The layout of the set reads the same generated height.
func TestTheSectionCaptionIsTheLooseLineOfItsText(t *testing.T) {
	frame := listFrame()
	tt := drawSidebar(t, &frame, recorder(t, new([]call), sidebarCommands...))
	header := element(t, tt, "core.sidebar.section.header", "left/git.log")
	name := element(t, tt, "core.sidebar.section.name", "left/git.log")
	if math.Abs(float64(header.Bounds.H-24)) > 0.01 {
		t.Fatalf("the caption of a section is %v high, want 24", header.Bounds.H)
	}
	if offset := name.Bounds.Y - header.Bounds.Y; math.Abs(float64(offset-6)) > 0.01 || math.Abs(float64(name.Bounds.H-16)) > 0.01 {
		t.Fatalf("the name stands %v below the top of its caption and is %v high, want 6 and 16", offset, name.Bounds.H)
	}
}

// A list section without caption has no caption row: no header element, and its body starts at the top of its slot, where the
// body of a captioned section starts one caption lower.
func TestAListSectionWithoutCaptionHasNoCaptionRow(t *testing.T) {
	seats := func(caption bool) (*ui.Tester, map[string]float64) {
		var calls []call
		frame := listFrame()
		frame.Sections[0].Caption = caption
		binder := recorder(t, &calls, sidebarCommands...)
		boxes := map[string]float64{}
		shell := drawShell(t)
		tt := ui.NewTester(func(c *ui.Context) {
			frameSidebar(c, 240, 400, func(c *ui.Context, shown bool) {
				shell.DrawSidebar(c, binder, frame, sidebarMetrics, 240, 400, shown, func(_ *ui.Context, seat workbench.SidebarSeat) {
					boxes[seat.Section] = seat.Box.Y
				})
			})
		}, 240, 400)
		return tt, boxes
	}
	tt, bare := seats(false)
	_, captioned := seats(true)
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.section.header", "left/fieldprobe.tree"); ok {
		t.Fatalf("a section without caption draws a caption row")
	}
	// The layout keeps the room of the caption that it draws: the generated height of sidebarSectionHeader.
	caption := float64(element(t, tt, "core.sidebar.section.header", "left/git.log").Bounds.H)
	if got := captioned["fieldprobe.tree"] - bare["fieldprobe.tree"]; math.Abs(got-caption) > 0.01 {
		t.Fatalf("the body of a section without caption starts %v above the captioned one, want %v", got, caption)
	}
	// The next section follows the body of 100 points directly, then its own caption.
	if got := bare["git.log"] - bare["fieldprobe.tree"]; math.Abs(got-(100+caption)) > 0.01 {
		t.Fatalf("the next body starts %v below, want %v", got, 100+caption)
	}
}
