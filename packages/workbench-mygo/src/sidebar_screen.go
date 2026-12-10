package workbench

import (
	"encoding/json"
	"fmt"
	"slices"
	"strconv"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The frame of a sidebar (docs/spec/plugins.md#sections): the section headers with their names, the tabs, the
// heights and the status line. The plugin draws the body of a section in a section surface, whose native view stands on the
// seat that this frame gives it.

const (
	sectionHeightMin = 32
	sectionHeightMax = 4096
)

// SidebarSection is a section of the set that a sidebar shows.
type SidebarSection struct {
	ID     string
	Name   string
	Plugin string
	// Height is the declared height of a section that does not fill.
	Height int
	// Fill is the declared height `fill`.
	Fill bool
	// Composition is the composition that the section declares.
	Composition json.RawMessage
	// Unload holds the declaration of unload of the section.
	Unload *surfaceUnload
	// Caption is the declared caption row of the section in a list set.
	Caption bool
}

// SidebarFrame is what a sidebar draws.
type SidebarFrame struct {
	// CardSide is the side of the card that a card sidebar stands on, and empty for a window sidebar. Its set stops before the band of
	// its grip on the inner edge of that side, the holder margin of sidebarSet in sidebarCard (docs/spec/components/sidebar.json); the
	// full sidebar column and its status line keep their size.
	CardSide string
	// Sidebar is `left`, `right` or `<card>:<side>`.
	Sidebar string
	Space   string
	// Layout is `list` or `tabs`.
	Layout string
	// Orientation is `vertical` or `horizontal`.
	Orientation string
	// Tab is the selected section of a `tabs` set.
	Tab string
	// Missing lists the sections of the set whose plugin is not loaded, in set order (docs/spec/plugins.md#missing-plugins).
	Missing []MissingSection
	// MissingLines is the warning of each plugin of the missing sections, which the sidebar shows as a notice (sidebar_missing.go).
	MissingLines []MissingLine
	// Notice is the newest notice of the sidebar, which its status line shows in place of Status, or nil when the sidebar has none.
	Notice *errorToast
	// Order lists the section ids of the set in set order, the loaded and the missing ones, which the tabs keep.
	Order []string
	// Side is `left` or `right` for a window sidebar and empty for a card sidebar.
	Side string
	// Scope is the scope that the applied value of the side comes from, which the fold control writes
	// (docs/spec/settings.md#scope-of-a-control).
	Scope string
	// Number is the place of the side in sidebarOrder, counted from 1; the head of a window sidebar shows it.
	Number int
	// SetTitle is the name of the set that the sidebar shows; the head of a window sidebar shows it.
	SetTitle string
	// Status is the shown status line, and empty for a window sidebar, which draws no status line (docs/spec/external-sidebars.md).
	Status string
	// Label is the accessible name of the head row: the status line of a card sidebar, and the side name of a window sidebar.
	Label    string
	Sections []SidebarSection
	// Set is the id of the set that the sidebar shows, and empty for a sidebar without a set.
	Set string
}

// SidebarSeat is the seat of a section surface. A section of an unselected tab keeps its surface, which is not visible.
type SidebarSeat struct {
	SurfaceID string
	Section   string
	Sidebar   string
	Plugin    string
	Title     string
	// Composition is the composition that the section declares.
	Composition json.RawMessage
	// Unload holds the declaration of unload of the section.
	Unload  *surfaceUnload
	Visible bool
	// Box is the body of the section, from the top left of the sidebar. A seat that is not visible has an empty box.
	Box layout.Rect
}

// SidebarSeats returns the seat of each section of the frame, in the order of the set.
func SidebarSeats(frame SidebarFrame) []SidebarSeat {
	seats := make([]SidebarSeat, len(frame.Sections))
	for i, section := range frame.Sections {
		seats[i] = seatOf(frame, section)
	}
	return seats
}

func seatOf(frame SidebarFrame, section SidebarSection) SidebarSeat {
	visible := true
	if frame.Layout == "tabs" {
		visible = section.ID == frame.Tab
	}
	return SidebarSeat{
		SurfaceID: frame.Space + "/" + frame.Sidebar + "/" + section.ID, Sidebar: frame.Sidebar,
		Section: section.ID, Plugin: section.Plugin, Title: section.Name, Composition: section.Composition, Unload: section.Unload, Visible: visible,
	}
}

func (s SidebarSection) fills() bool { return s.Fill }

func (s SidebarSection) points() float32 { return float32(s.Height) }

// captionH is the height of the caption of section in a list set: the caption row when the section declares it and none otherwise.
func (m SidebarMetrics) captionH(section SidebarSection) float32 {
	if !section.Caption {
		return 0
	}
	return m.SectionCapH
}

// SectionHeights returns the height of the body of each section of a vertical list in a set of the height room: the open
// section with a height has it, fill sections share what the other sections leave and keep their caption, when they declare
// one, and the minimum height, and a section with a height gives way when the set is shorter, because a view is a native view
// that no overflow clips (docs/spec/plugins.md#sections).
func SectionHeights(sections []SidebarSection, metrics SidebarMetrics, room float32) []float32 {
	fixed, shrinking, fillCaps, fills := float32(0), float32(0), float32(0), 0
	for _, section := range sections {
		caption := metrics.captionH(section)
		switch {
		case section.fills():
			fills++
			fillCaps += caption
		default:
			fixed += caption + section.points()
			shrinking += caption + section.points()
		}
	}
	share := metrics.SectionMinH
	if fills > 0 {
		share = max(metrics.SectionMinH, (room-fixed-fillCaps)/float32(fills))
	}
	over := fixed + fillCaps + float32(fills)*metrics.SectionMinH - room
	if fills > 0 && share > metrics.SectionMinH {
		over = 0
	}
	scale := float32(1)
	if over > 0 && shrinking > 0 {
		scale = max(0, 1-over/shrinking)
	}
	heights := make([]float32, len(sections))
	for i, section := range sections {
		caption := metrics.captionH(section)
		switch {
		case section.fills():
			heights[i] = share
		default:
			heights[i] = max(0, (caption+section.points())*scale-caption)
		}
	}
	return heights
}

// sectionParam is the parameter of the commands of a section.
type sectionParam struct {
	Sidebar string `json:"sidebar"`
	Section string `json:"section"`
}

// settingsPatchParam is the parameter of core.settings.set.
type settingsPatchParam struct {
	Patch map[string]any `json:"patch"`
	Scope string         `json:"scope,omitempty"`
}

// seatDrawer draws what stands on a seat. It runs for every section of the sidebar, so a seat that is not visible stays known.
type seatDrawer func(c *ui.Context, seat SidebarSeat)

// sectionItem tells the elements of the section apart from the same elements of another sidebar.
func sectionItem(frame SidebarFrame, section SidebarSection) string {
	return frame.Sidebar + "/" + section.ID
}

// setInsets are the insets of the set of the frame in its column: the divider on the inner edge of the side of a card sidebar, where
// the generated sidebarSet draws its margin, and none for a window sidebar.
func (f SidebarFrame) setInsets(divider float32) (inset struct{ Top, Right, Bottom, Left float32 }) {
	switch f.CardSide {
	case "left":
		inset.Right = divider
	case "right":
		inset.Left = divider
	case "top":
		inset.Bottom = divider
	case "bottom":
		inset.Top = divider
	}
	return inset
}

// sidebarBands returns the height of the band above the set and of the band below it: a window sidebar has its head above the set and
// no status line, and a card sidebar has its status line below it (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func sidebarBands(frame SidebarFrame, metrics SidebarMetrics) (top, bottom float32) {
	// The head of a window sidebar is the head of a card (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	if frame.Side != "" {
		return metrics.HeadH, 0
	}
	return 0, metrics.FootH
}

// noSetText is the text of a window sidebar of no set, which names where a set is chosen.
const noSetText = "세트 없음 — 설정 › 작업 공간에서 고른다"

// DrawSidebar draws the sidebar of the frame in a box of width and height. seat runs in the body of an open section, where the
// native view of the section surface stands, and at the end for each section that is not visible. The shell draws it, so its
// parts read the steps of the scale of the shell (docs/spec/host-parity.md#the-scale).
func (s *Shell) DrawSidebar(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, height float32, shown bool, seat seatDrawer) {
	// A window sidebar has its head as the top row and no status line, and a card sidebar has its status line as the bottom row
	// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	window := frame.Side != ""
	// The generated parts of the sidebar bind their elements and presses in binder, the binder of the window that shows the sidebar.
	if binder != nil && binder != s.binder {
		shellBinder := s.binder
		s.binder = binder
		defer func() { s.binder = shellBinder }()
	}
	// The caption of a section is the generated sidebarSectionHeader, and the layout of the set reads its height.
	metrics.SectionCapH = s.sidebarSectionHeaderHeight()
	bandTop, bandBottom := sidebarBands(frame, metrics)
	room := height - bandTop - bandBottom
	inset := frame.setInsets(float32(s.options.Declared.ChromeNumber("divider", "px")))
	setWidth := max(float32(0), width-inset.Left-inset.Right)
	setRoom := max(float32(0), room-inset.Top-inset.Bottom)
	// The group of the sidebar is its set, as the page names its container when it draws a set, and the set holds no status line. A
	// sidebar without a set is a group as a whole and has no element.
	named := frame.Set != ""
	// A seat names the place of its body, which the insets of the set move.
	body := func(c *ui.Context, place SidebarSeat) {
		place.Box.X += float64(inset.Left)
		place.Box.Y += float64(inset.Top + bandTop)
		seat(c, place)
	}
	// The body is drawn in the box of the caller, which clips it; shown is the × of the head while the pointer is over the frame
	// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	{
		if window {
			s.drawSidebarHead(c, binder, frame, metrics, shown)
		}
		// The set takes all the room, so a set of short sections leaves the status line at the bottom.
		sections := func() {
			switch {
			// A window sidebar of no set shows where a set is chosen in place of its sections
			// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
			case window && !named:
				s.sidebarNoSet(c, noSetText)
			case frame.Layout == "tabs":
				s.drawSectionTabs(c, binder, frame, metrics, setWidth, setRoom, body)
			case frame.Orientation == "horizontal":
				s.drawHorizontalList(c, frame, metrics, setWidth, setRoom, body)
			default:
				s.drawVerticalList(c, frame, metrics, setWidth, setRoom, body)
			}
		}
		// The named set stands in the generated sidebarSet, which takes the divider on the inner edge of the side of a card sidebar.
		if named {
			s.sidebarSet(c, setWidth, setRoom, func() {
				sidebarNamedSet(c, binder, frame, setWidth, setRoom).Children(sections)
			}, frame.Layout == "list" && frame.Orientation == "horizontal", frame.CardSide == "left", frame.CardSide == "right", frame.CardSide == "top", frame.CardSide == "bottom", false)
		} else {
			sidebarPlainSet(c, width, room).Children(sections)
		}
		if !window {
			s.drawSidebarStatus(c, binder, frame, metrics)
		}
	}
	for _, place := range SidebarSeats(frame) {
		if !place.Visible {
			seat(c, place)
		}
	}
}

// HideSidebar draws the sidebar of a folded side as the page keeps it under display:none: every element of its set and its status
// line stays without a place, so the elements of each name follow the order of the sidebars, and every section keeps its seat
// without a body.
func HideSidebar(c *ui.Context, binder *Binder, frame SidebarFrame, seat seatDrawer) {
	if frame.Set != "" {
		hiddenSet(c, binder, frame, func() {
			if frame.Layout == "tabs" {
				hiddenTabList(c, binder, frame, func() {
					for _, section := range frame.Sections {
						binder.Absent(c, "core.sidebar.section.tab", "core.sidebar.section.select", sectionItem(frame, section),
							sectionParam{frame.Sidebar, section.ID}).Role(ui.RoleTab).Label(section.Name)
					}
				})
			}
			for _, section := range frame.Sections {
				item := sectionItem(frame, section)
				absentSection(c, binder, frame, section).Children(func() {
					if frame.Layout == "tabs" {
						return
					}
					hiddenSection(c, binder, item, section.Name, func() {
						hiddenSectionName(c, binder, item, section.Name)
					})
				})
			}
		})
	}
	if frame.Side == "" {
		hiddenStatus(c, binder, frame)
	}
	for _, place := range SidebarSeats(frame) {
		place.Visible = false
		seat(c, place)
	}
}

// drawSectionHeader draws the caption of a section that declares one: its name as the design text line .sb-sec. A caption is not
// a control.
func (s *Shell) drawSectionHeader(c *ui.Context, frame SidebarFrame, section SidebarSection) {
	if !section.Caption {
		return
	}
	item := sectionItem(frame, section)
	s.sidebarSectionHeader(c, "core.sidebar.section.header", section.Name, item, func() {
		s.sidebarSectionName(c, "core.sidebar.section.name", section.Name, item)
	})
}

// drawSidebarSeat draws the body of the section, which is the seat of its section surface, at box: the generated body of the size of box holds
// the seat of the surface.
func (s *Shell) drawSidebarSeat(c *ui.Context, frame SidebarFrame, section SidebarSection, box layout.Rect, seat seatDrawer) {
	place := seatOf(frame, section)
	place.Box = box
	window, err := s.windowView()
	if err != nil {
		s.failWindowRead(err)
		window.Scale = 1
	}
	id := place.SurfaceID
	s.sidebarSectionBody(c, float32(box.W), float32(box.H), func() {
		seatBox(c, place, func(box ui.Rect) {
			finalBox := DevicePixels(layout.Rect{X: float64(box.X), Y: float64(box.Y), W: float64(box.W), H: float64(box.H)}, window.Scale)
			s.surfaces.seatBoxes[id] = ui.Rect{X: float32(finalBox.X), Y: float32(finalBox.Y), W: float32(finalBox.W), H: float32(finalBox.H)}
			s.surfaces.drawn[id] = finalBox
			if current, ok := s.surfaces.seated[id]; ok {
				current.Box = finalBox
				s.surfaces.seated[id] = current
			}
		}, func() { seat(c, place) })
	})
}

func (s *Shell) drawVerticalList(c *ui.Context, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	heights := SectionHeights(frame.Sections, metrics, room)
	verticalScroll(c, width, room, func() {
		listColumn(c, width, func() {
			y := float32(0)
			for i, section := range frame.Sections {
				s.sidebarSection(c, "core.sidebar.section", section.Name, sectionItem(frame, section), width, metrics.captionH(section)+heights[i], func() {
					s.drawSectionHeader(c, frame, section)
					s.drawSidebarSeat(c, frame, section, layout.Rect{Y: float64(y + metrics.captionH(section)), W: float64(width), H: float64(heights[i])}, seat)
				})
				y += metrics.captionH(section) + heights[i]
			}
		})
	})
}

// drawHorizontalList divides the width equally among the sections within the height of the set.
func (s *Shell) drawHorizontalList(c *ui.Context, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	share, x := float32(0), float32(0)
	if n := len(frame.Sections); n > 0 {
		share = width / float32(n)
	}
	sectionRow(c, width, room, func() {
		for _, section := range frame.Sections {
			s.sidebarSection(c, "core.sidebar.section", section.Name, sectionItem(frame, section), share, room, func() {
				s.drawSectionHeader(c, frame, section)
				s.drawSidebarSeat(c, frame, section, layout.Rect{X: float64(x), Y: float64(metrics.captionH(section)), W: float64(share), H: float64(room - metrics.captionH(section))}, seat)
			})
			x += share
		}
	})
}

// drawSectionTabs draws the row of tabs and only the section of the selected tab.
func (s *Shell) drawSectionTabs(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	// Order lists every section of the set (fill), so a loaded section outside it would draw no tab; the frame is refused instead.
	for _, section := range frame.Sections {
		if !slices.Contains(frame.Order, section.ID) {
			panic(fmt.Sprintf("sidebar %s: section %s is not in Order", frame.Sidebar, section.ID))
		}
	}
	strip := tabStripHeight(c, frame, metrics, width)
	top := strip + metrics.TabsMb
	// The set is the column of its strip and the section of the selected tab (sidebarSet): the strip has its content height, and the section
	// fills the room that the strip leaves.
	// The column of the tabs stands in the set that holds the margin of the side, so it takes none of its own.
	s.sidebarSet(c, width, room, func() {
		// The generated strip holds the margin below it, so the box of the strip takes the strip and its margin at its content height.
		s.sidebarTabsBox(c, width, 0, func() {
			s.sidebarTabStrip(c, "core.sidebar.tabs", frame.Sidebar, func() {
				// The tabs keep the order of the set. A tab of a missing section is dimmed and its name struck through; it selects nothing
				// (docs/spec/plugins.md#missing-plugins).
				for _, id := range frame.Order {
					if section, ok := sectionOf(frame, id); ok {
						s.sidebarTab(c, "core.sidebar.section.tab", "core.sidebar.section.select", section.Name, sectionItem(frame, section),
							sectionParam{frame.Sidebar, section.ID}, section.ID == frame.Tab, false)
						continue
					}
					s.sidebarTab(c, "core.sidebar.section.tab", "", id, frame.Sidebar+"/"+id, nil, false, true)
				}
			})
		})
		for _, section := range frame.Sections {
			if section.ID != frame.Tab {
				absentSection(c, binder, frame, section)
				continue
			}
			// The section of the selected tab is a fill section below the strip, whatever height its plugin declares.
			s.sidebarSection(c, "core.sidebar.section", section.Name, sectionItem(frame, section), width, sizeFill, func() {
				s.drawSidebarSeat(c, frame, section, layout.Rect{Y: float64(top), W: float64(width), H: float64(room - top)}, seat)
			})
		}
	}, false, false, false, false, false, false)
}

// tabChipHeight is the height of a section tab chip: one line of its text between its vertical padding.
func tabChipHeight(metrics SidebarMetrics) float32 {
	// The line of a chip is the line box of sidebar-section-line, its whole points rounded down, as sidebarTab draws its text.
	return lineBox(metrics.TabText, metrics.TabLine) + 2*metrics.TabPadY
}

// cardStatusName is the element name of the status line of a card sidebar. A window sidebar has no status line
// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
const cardStatusName = "core.card.sidebar.status"

// drawSidebarStatus draws the status line at the bottom of a card sidebar, the generated sidebarStatus of the frame. It shows the notice of
// the frame when it has one, and otherwise the status text of the frame as the generated cardStatusText.
func (s *Shell) drawSidebarStatus(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics) {
	label := frame.Status
	if frame.Notice != nil {
		label = frame.Notice.title
	}
	// The status line of an open side; a folded side keeps it without a place (HideSidebar), so the line passes no fold.
	s.sidebarStatus(c, cardStatusName, label, frame.Sidebar, metrics.BorderWidth, func() {
		if frame.Notice != nil {
			// The line stands in sidebarLineHold of the spec, as on the page and in gpuikit (docs/spec/components/sidebar.json).
			s.sidebarLineHold(c, func() {
				s.drawNoticeLine(c, frame.Sidebar, frame.Notice.title, frame.Notice)
			})
			return
		}
		s.cardStatusText(c, frame.Status, s.palette.Muted)
	}, false)
}

// drawSidebarHead draws the head row at the top of a window sidebar: the place of the side in sidebarOrder as the text of the head, the
// name of its set (the side name without a set), the layout badge Tab or List of the set, and the × that turns the side off. shown tells
// whether the pointer is over the sidebar or the sidebar has focus: the × is absent otherwise, as the page keeps it hidden.
func (s *Shell) drawSidebarHead(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, shown bool) {
	name, badge := sideNames[frame.Side], ""
	if frame.Set != "" {
		name, badge = frame.SetTitle, "목록"
		if frame.Layout == "tabs" {
			badge = "탭"
		}
	}
	// The element core.sidebar.head is the head row: the place, the name and the badge stand in it, as in the page (sidebarHead of
	// packages/workbench/components-card.js).
	s.sidebarHead(c, "core.sidebar.head", sideNames[frame.Side]+" 창 사이드바", frame.Sidebar, func() {
		s.sidebarHeadOrder(c, strconv.Itoa(frame.Number))
		s.sidebarHeadTitle(c, name)
		if badge != "" {
			s.sidebarHeadLayout(c, "", badge)
		}
		// The spacer takes the free space of the head before the hide button, as the design's .sp does (docs/design/settings-projects-plugins.html).
		statusSpacer(c)
		// The × is sidebarFold of the spec in sidebarFoldHold, which shows it while the pointer is over the sidebar or the sidebar has
		// the focus.
		title := sideNames[frame.Side] + " 창 사이드바 숨기기"
		params := settingChange{Key: frame.Side, Value: false, Scope: frame.Scope}
		// The element of a fold that does not show stays without an area, so a command reaches it, as the page keeps its button.
		if !shown {
			binder.Absent(c, "core.sidebar.fold", "core.settings.change", frame.Side, params).Label(title)
			return
		}
		s.sidebarFoldHold(c, frame.Side, func() {
			s.sidebarFold(c, "core.sidebar.fold", "core.settings.change", title, "card-close", frame.Side, params)
		}, shown)
	})
}
