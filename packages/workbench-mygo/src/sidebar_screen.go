package workbench

import (
	"encoding/json"
	"fmt"
	"math"
	"slices"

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

// foldIcons holds the parsed icon of a fold control by its path and stroke.
var foldIcons = map[string]*ui.SVG{}

// foldIcon is the glyph of the path d at the icon stroke of the chrome, as the other buttons of a card have it.
func foldIcon(d string, stroke float32) *ui.SVG {
	key := fmt.Sprintf("%s %g", d, stroke)
	icon, ok := foldIcons[key]
	if !ok {
		icon = ui.MustParseSVG([]byte(fmt.Sprintf(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="%g" stroke-linecap="round" stroke-linejoin="round"><path d="%s"/></svg>`, stroke, d)))
		foldIcons[key] = icon
	}
	return icon
}

// strokeIcon is the stroke icon of the shapes of body.
func strokeIcon(body string) *ui.SVG {
	return ui.MustParseSVG([]byte(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#888" ` +
		`stroke-width="2" stroke-linecap="round" stroke-linejoin="round">` + body + `</svg>`))
}

// SidebarMetrics are the chrome metrics of workbench.json that the frame reads, in points.
type SidebarMetrics struct {
	// OrderMin, OrderPad and OrderRadius are the minimum box, the side padding and the corner radius of the order badge of a head, and
	// OrderText its text size at the size setting. OrderWeight and OrderFont are its weight and its font stack, and OrderBg its background
	// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	OrderMin, OrderPad, OrderRadius, OrderText float32
	OrderWeight                                int
	// HeadText and HeadDesc are the sizes of the name and of the layout word of a head; HeadWeight and HeadFont their weight and font stack;
	// HeadNameColor and HeadDescColor their colors (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	HeadText, HeadDesc           float32
	HeadWeight                   int
	HeadFont                     string
	HeadNameColor, HeadDescColor ui.Color
	// SectionCapText is the size of the caption of a section, SectionCapWeight and SectionCapFont its weight and font stack, and
	// SectionCapColor its color (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	SectionCapText float32
	// SectionCapTop and SectionCapBottom are the margins of the caption above and below its line, and SectionCapLine the line
	// height of its text as a share of its size (the design .sb-sec: margin 6px 0 2px in the body line height 1.5).
	SectionCapTop, SectionCapBottom, SectionCapLine float32
	SectionCapWeight                                int
	SectionCapFont                                  string
	SectionCapColor                                 ui.Color
	// SectionTabText is the label color of an unselected section tab (fg2).
	SectionTabText ui.Color
	// The tabs of a tabs set are chips in a row that wraps, the design .sb-tabs and .sb-tab (docs/design/settings-projects-plugins.html): TabText is the size of the
	// text of a chip in the font stack TabFont, TabPadY and TabPadX its padding, TabRadius its radius and TabBg its background; TabGap
	// is the gap between the chips, TabsMb the margin below the row, and TabMissOpacity the opacity of the chip of a missing section.
	TabText, TabPadY, TabPadX, TabRadius, TabGap, TabsMb, TabMissOpacity float32
	// TabRingW and TabRingMix are the width and the accent share of the ring of the selected chip, an inset shadow that takes no room
	// (set-tab-ring-w and set-tab-ring-mix).
	TabRingW, TabRingMix float32
	TabFont              string
	TabBg                ui.Color
	OrderFont            string
	OrderBg              ui.Color
	HeadH                float32
	// SidebarHeadGap is the gap between the items of the head of a window sidebar, the design .sb-h metric sidebar-head-gap; the head is
	// HeadH high, the head of a card (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	SidebarHeadGap float32
	FootH          float32
	SectionMinH    float32
	// SectionHeadGap, SectionHeadPad and SectionHeadText are the gap, the side padding and the text size of a section header.
	SectionHeadGap  float32
	SectionHeadPad  float32
	SectionHeadText float32
	// SectionHeadWeight and SectionHeadFont are the weight and the font stack of the name of a section, which the page draws in the font of
	// the system whatever font the settings choose.
	SectionHeadWeight float32
	SectionHeadFont   string
	// SectionHeadLine is the line height of the name of a section, the ratio of the chrome metrics that every text of the workbench has.
	SectionHeadLine float32
	// ChipOnMix is the share of the accent that the selected tab of a `tabs` set takes as its background (the design .c-seg-b.on).
	ChipOnMix float32
	// SectionHeadMix and SectionHeadHoverMix are the shares of the text color over the card in a section band, and in a band under
	// the pointer.
	SectionHeadMix      float32
	SectionHeadHoverMix float32
	// StatusGap and StatusPad are the gap and the side padding of a status line. BorderWidth and StatusText follow the settings of the
	// window: the width of a line and the size of a caption.
	StatusGap, StatusPad, BorderWidth, StatusText float32
	// CardHeadGap and CardHeadPad are the gap and the side padding of a card header, which the head of a window sidebar takes.
	CardHeadGap, CardHeadPad float32
	// Warn is the color of a warning in a status line, which the host gives through its options.
	Warn ui.Color
	// FoldButton and FoldIcon are the sizes of the fold control of a status line and of its icon.
	FoldButton float32
	FoldIcon   float32
	// IconStroke is the stroke of its icon, FoldRadiusRatio the share of the theme radius in its corners, and FoldHoverMix the share
	// of the text color in its background under the pointer.
	IconStroke, FoldRadiusRatio, FoldHoverMix float32
}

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
}

// SidebarFrame is what a sidebar draws.
type SidebarFrame struct {
	// SetInsets reserve a card border and native-input grip outside the exposed
	// set. The full sidebar column and its status line keep their original size.
	SetInsets struct{ Top, Right, Bottom, Left float32 }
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
	// Rail is the color of the mark of the selected tab.
	Rail ui.Color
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

// SectionCapH is the height of the caption of a section in a list set: one line of its text between its margins. The line is a line
// box of whole points, as WebKit lays out the .sb-sec line of the page.
func (m SidebarMetrics) SectionCapH() float32 {
	return m.SectionCapTop + m.sectionCapLineBox() + m.SectionCapBottom
}

// sectionCapLineBox is the line box of the caption text of a section.
func (m SidebarMetrics) sectionCapLineBox() float32 {
	return lineBox(m.SectionCapText, m.SectionCapLine)
}

func (s SidebarSection) fills() bool { return s.Fill }

func (s SidebarSection) points() float32 { return float32(s.Height) }

// SectionHeights returns the height of the body of each section of a vertical list in a set of the height room: the open
// section with a height has it, fill sections share what the other sections leave and keep their head and the minimum
// height, and a section with a height gives way when the set is shorter, because a view is a native view that no overflow
// clips (docs/spec/plugins.md#sections).
func SectionHeights(sections []SidebarSection, metrics SidebarMetrics, room float32) []float32 {
	caption := metrics.SectionCapH()
	fixed, shrinking, fills := float32(0), float32(0), 0
	for _, section := range sections {
		switch {
		case section.fills():
			fills++
		default:
			fixed += caption + section.points()
			shrinking += caption + section.points()
		}
	}
	least := caption + metrics.SectionMinH
	share := least
	if fills > 0 {
		share = max(least, (room-fixed)/float32(fills))
	}
	over := fixed + float32(fills)*least - room
	if fills > 0 && share > least {
		over = 0
	}
	scale := float32(1)
	if over > 0 && shrinking > 0 {
		scale = max(0, 1-over/shrinking)
	}
	heights := make([]float32, len(sections))
	for i, section := range sections {
		switch {
		case section.fills():
			heights[i] = share - caption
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

// sidebarBands returns the height of the band above the set and of the band below it: a window sidebar has its head above the set and
// no status line, and a card sidebar has its status line below it (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func sidebarBands(frame SidebarFrame, metrics SidebarMetrics) (top, bottom float32) {
	// The head of a window sidebar is the head of a card (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	if frame.Side != "" {
		return metrics.HeadH, 0
	}
	return 0, metrics.FootH
}

// DrawSidebar draws the sidebar of the frame in a box of width and height. seat runs in the body of an open section, where the
// native view of the section surface stands, and at the end for each section that is not visible.
func DrawSidebar(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, height float32, seat seatDrawer) {
	// A window sidebar has its head as the top row and no status line, and a card sidebar has its status line as the bottom row
	// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	window := frame.Side != ""
	bandTop, bandBottom := sidebarBands(frame, metrics)
	room := height - bandTop - bandBottom
	inset := frame.SetInsets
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
	whole := sidebarWhole(c, width, height)
	if !named {
		whole.Role(ui.RoleGroup).Label(frame.Sidebar)
	}
	// The × of the head shows while the pointer is over the sidebar or the sidebar has focus (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	shown := whole.Hovered() || whole.FocusWithin()
	whole.Children(func() {
		if window {
			drawSidebarHead(c, binder, frame, metrics, shown)
		}
		// The set takes all the room, so a set of short sections leaves the status line at the bottom.
		var set ui.Element
		if named {
			set = sidebarNamedSet(c, binder, frame, setWidth, setRoom, inset)
		} else {
			set = sidebarPlainSet(c, width, room)
		}
		set.Children(func() {
			switch {
			case frame.Layout == "tabs":
				drawSectionTabs(c, binder, frame, metrics, setWidth, setRoom, body)
			case frame.Orientation == "horizontal":
				drawHorizontalList(c, binder, frame, metrics, setWidth, setRoom, body)
			default:
				drawVerticalList(c, binder, frame, metrics, setWidth, setRoom, body)
			}
		})
		if !window {
			drawSidebarStatus(c, binder, frame, metrics)
		}
	})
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

// drawSectionHeader draws the caption of a section: its name as the design text line .sb-sec. A caption is not a control.
func drawSectionHeader(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, metrics SidebarMetrics) {
	item := sectionItem(frame, section)
	sectionHeader(c, binder, item, section.Name, metrics, func() {
		sectionTitle(c, binder, item, section.Name, metrics)
	})
}

// drawSeat draws the body of the section, which is the seat of its section surface, at box.
func drawSeat(c *ui.Context, frame SidebarFrame, section SidebarSection, box layout.Rect, seat seatDrawer) {
	place := seatOf(frame, section)
	place.Box = box
	seatBox(c, place, box, func() { seat(c, place) })
}

func drawVerticalList(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	heights := SectionHeights(frame.Sections, metrics, room)
	verticalScroll(c, width, room, func() {
		listColumn(c, width, func() {
			y := float32(0)
			for i, section := range frame.Sections {
				sectionColumn(c, binder, frame, section, func() {
					drawSectionHeader(c, binder, frame, section, metrics)
					drawSeat(c, frame, section, layout.Rect{Y: float64(y + metrics.SectionCapH()), W: float64(width), H: float64(heights[i])}, seat)
				})
				y += metrics.SectionCapH() + heights[i]
			}
		})
	})
}

// drawHorizontalList divides the width equally among the sections within the height of the set.
func drawHorizontalList(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	share, x := float32(0), float32(0)
	if n := len(frame.Sections); n > 0 {
		share = width / float32(n)
	}
	sectionRow(c, width, room, func() {
		for _, section := range frame.Sections {
			sectionColumnWide(c, binder, frame, section, share, func() {
				drawSectionHeader(c, binder, frame, section, metrics)
				drawSeat(c, frame, section, layout.Rect{X: float64(x), Y: float64(metrics.SectionCapH()), W: float64(share), H: float64(room - metrics.SectionCapH())}, seat)
			})
			x += share
		}
	})
}

// drawSectionTabs draws the row of tabs and only the section of the selected tab.
func drawSectionTabs(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, width, room float32, seat seatDrawer) {
	// Order lists every section of the set (fill), so a loaded section outside it would draw no tab; the frame is refused instead.
	for _, section := range frame.Sections {
		if !slices.Contains(frame.Order, section.ID) {
			panic(fmt.Sprintf("sidebar %s: section %s is not in Order", frame.Sidebar, section.ID))
		}
	}
	theme := c.Theme()
	strip := tabStripHeight(c, frame, metrics, width)
	top := strip + metrics.TabsMb
	// The set keeps the height of the room, so a section with an integer height leaves the status line at the end of the sidebar.
	setTabs(c, width, room, func() {
		setTabStrip(c, binder, frame, width, strip, metrics, func() {
			// The tabs keep the order of the set. A tab of a missing section is dimmed and its name struck through; it selects nothing
			// (docs/spec/plugins.md#missing-plugins).
			for _, id := range frame.Order {
				if section, ok := sectionOf(frame, id); ok {
					drawSectionTab(c, binder, frame, section, metrics, theme)
					continue
				}
				setTabMissing(c, id, metrics, theme.TextMuted)
			}
		})
		for _, section := range frame.Sections {
			height := room - top
			if !section.fills() {
				height = min(height, section.points())
			}
			if section.ID != frame.Tab {
				absentSection(c, binder, frame, section)
				continue
			}
			setSection(c, binder, frame, section, func() {
				drawSeat(c, frame, section, layout.Rect{Y: float64(top), W: float64(width), H: float64(height)}, seat)
			})
		}
	})
}

// tabChipHeight is the height of a section tab chip: one line of its text between its vertical padding.
func tabChipHeight(metrics SidebarMetrics) float32 {
	return lineBox(metrics.TabText, metrics.SectionHeadLine) + 2*metrics.TabPadY
}

// tabStripHeight is the height of the row of the chips of a tabs set of the width: the rows that the chips fill when they wrap at the
// width, the tab gap apart. The body of the selected section starts below it, so the height is computed before the row is drawn.
func tabStripHeight(c *ui.Context, frame SidebarFrame, metrics SidebarMetrics, width float32) float32 {
	rows, x := float32(1), float32(0)
	for _, id := range frame.Order {
		name, weight := id, int(metrics.SectionHeadWeight)
		if section, ok := sectionOf(frame, id); ok {
			name = section.Name
			if section.ID == frame.Tab {
				weight = 600
			}
		}
		chip := spanWidth(c, ui.Span{Text: name, Size: metrics.TabText, Font: metrics.TabFont, Weight: weight}) + 2*metrics.TabPadX
		switch {
		case x == 0:
			x = chip
		case x+metrics.TabGap+chip > width:
			rows, x = rows+1, chip
		default:
			x += metrics.TabGap + chip
		}
	}
	return rows*tabChipHeight(metrics) + (rows-1)*metrics.TabGap
}

// drawSectionTab draws the tab of section. Selected tells that the tab is chosen and paints the accent color, which the plain
// background replaces: the selected tab differs in its text color and its rail mark.
func drawSectionTab(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, metrics SidebarMetrics, theme *ui.Theme) {
	selected := section.ID == frame.Tab
	color := metrics.SectionTabText
	if selected {
		color = theme.Text
	}
	tab := binder.Press(c, "core.sidebar.section.tab", "core.sidebar.section.select", sectionItem(frame, section), sectionParam{frame.Sidebar, section.ID}).
		Role(ui.RoleTab).Selected(selected)
	weight := styleSectionTab(tab, selected, frame, metrics, theme)
	tab.Children(func() {
		setTabLabel(c, section.Name, color, weight, metrics)
	})
}

// cardStatusName is the element name of the status line of a card sidebar. A window sidebar has no status line
// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
const cardStatusName = "core.card.sidebar.status"

// drawSidebarStatus draws the status line at the bottom of a card sidebar. It shows the notice of the frame when it has one, and otherwise
// the status text of the frame.
func drawSidebarStatus(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics) {
	theme := c.Theme()
	label := frame.Status
	if frame.Notice != nil {
		label = frame.Notice.title
	}
	sidebarStatusRow(c, binder, frame, metrics, theme.Border, label, func() {
		if frame.Notice != nil {
			sidebarNoticeLine(c, binder, frame.Notice, metrics)
			return
		}
		statusText(c, frame.Status, metrics, theme.TextMuted)
	})
}

// drawSidebarHead draws the head row at the top of a window sidebar: the place of the side in sidebarOrder as the text of the head, the
// name of its set (the side name without a set), the layout badge Tab or List of the set, and the × that turns the side off. shown tells
// whether the pointer is over the sidebar or the sidebar has focus: the × is absent otherwise, as the page keeps it hidden.
func drawSidebarHead(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, shown bool) {
	theme := c.Theme()
	name, badge := sideNames[frame.Side], ""
	if frame.Set != "" {
		name, badge = frame.SetTitle, "목록"
		if frame.Layout == "tabs" {
			badge = "탭"
		}
	}
	// The element core.sidebar.head is the head row: the place, the name and the badge stand in it, as in the page (sidebarHead of
	// packages/workbench/components-card.js).
	setHeader(c, binder, frame, metrics, func() {
		headNumber(c, frame, metrics, theme.Text)
		headTitle(c, name, metrics, metrics.HeadNameColor)
		if badge != "" {
			headBadge(c, badge, metrics, metrics.HeadDescColor)
		}
		// The spacer takes the free space of the head before the hide button, as the design's .sp does (docs/design/settings-projects-plugins.html).
		statusSpacer(c)
		icon, title := foldIcon(foldPaths[frame.Side], metrics.IconStroke), sideNames[frame.Side]+" 창 사이드바 숨기기"
		params := settingChange{Key: frame.Side, Value: false, Scope: frame.Scope}
		if !shown {
			binder.Absent(c, "core.sidebar.fold", "core.settings.change", frame.Side, params).Label(title)
			return
		}
		fold := binder.Press(c, "core.sidebar.fold", "core.settings.change", frame.Side, params).Label(title).Size(metrics.FoldButton, metrics.FoldButton).
			Radius(float32(math.Round(float64(theme.Radius * metrics.FoldRadiusRatio))))
		color := styleFoldHover(fold, theme, metrics)
		fold.Children(func() {
			headFoldIcon(c, icon, metrics, color)
		})
	})
}
