package workbench

import (
	"fmt"
	"math"
	"strings"

	"github.com/egoist/mygo/ui"
)

// The sections of a set whose plugin is not loaded (docs/spec/plugins.md#missing-plugins). The sidebar draws none of them. The warning of each
// missing plugin is a notice whose source is the sidebar (missingNotices), and the status line shows the newest notice of the sidebar; in a tab
// layout a dimmed tab is drawn for each missing section.

// MissingSection is a section of a set whose plugin is not loaded. Plugin is the id before the first `.` of the section.
type MissingSection struct {
	ID     string `json:"id"`
	Plugin string `json:"plugin"`
}

// PluginLine is the state of a plugin that a missing section names: its name, which the catalog gives or its id, and its state, which is
// the state of its row in the plugin status ("available" for a catalog plugin that is not installed, "" when the catalog and the installed
// plugins do not list it).
type PluginLine struct {
	Name  string
	State string
}

// MissingAction is the button of a missing-plugin line: the label and the command that it runs with its params.
type MissingAction struct {
	Label   string
	Command string
	Params  map[string]any
}

// MissingLine is the warning of one plugin that the sets have missing sections of. Count is the number of such sections in the frame. Title
// names the plugin, and Text states its state and the count of its sections.
type MissingLine struct {
	Plugin string
	Count  int
	Title  string
	Text   string
	Action *MissingAction
}

// MissingLines returns one warning for each plugin of the missing sections of the frame, in the order of their first section, with the number of
// its sections. plugin returns the state of a plugin id; nil reports every plugin as absent from the catalog and the installed plugins. A plugin
// in a state without a remedy (reload, unread, host) has no line, and its plugin page names the state.
func MissingLines(frame SidebarFrame, plugin func(id string) PluginLine) []MissingLine {
	type pending struct {
		line  MissingLine
		state PluginLine
	}
	var pendings []pending
	// index holds the position of each plugin in pendings, or -1 for a plugin that has no line.
	index := map[string]int{}
	for _, section := range frame.Missing {
		if i, ok := index[section.Plugin]; ok {
			if i >= 0 {
				pendings[i].line.Count++
			}
			continue
		}
		state := PluginLine{Name: section.Plugin}
		if plugin != nil {
			state = plugin(section.Plugin)
		}
		if state.Name == "" {
			state.Name = section.Plugin
		}
		if !hasMissingLine(state.State) {
			index[section.Plugin] = -1
			continue
		}
		index[section.Plugin] = len(pendings)
		pendings = append(pendings, pending{line: MissingLine{Plugin: section.Plugin, Count: 1}, state: state})
	}
	lines := make([]MissingLine, 0, len(pendings))
	for _, p := range pendings {
		lines = append(lines, missingLine(p.line.Plugin, p.state, p.line.Count))
	}
	return lines
}

// hasMissingLine tells whether a plugin in the state has a line: the states that have a remedy in the line (docs/spec/plugins.md#missing-plugins).
func hasMissingLine(state string) bool {
	switch state {
	case "", "available", "disabled", "refused", "requires":
		return true
	}
	return false
}

// missingLine builds the warning of a plugin with the title, the text and the button of its state (docs/spec/plugins.md#missing-plugins).
func missingLine(id string, state PluginLine, count int) MissingLine {
	// The title names the plugin by its name and its id, and shows the id alone when the name is the id, so the id is not repeated.
	title := id
	if state.Name != "" && state.Name != id {
		title = fmt.Sprintf("%s(%s)", state.Name, id)
	}
	line := MissingLine{Plugin: id, Count: count, Title: title}
	params := map[string]any{"plugin": id}
	switch state.State {
	case "":
		line.Text = fmt.Sprintf("플러그인이 없어 섹션 %d개를 못 보여 준다.", count)
	case "available":
		line.Text = fmt.Sprintf("플러그인이 없어 섹션 %d개를 못 보여 준다.", count)
		line.Action = &MissingAction{Label: state.Name + " 설치", Command: "core.plugins.install", Params: params}
	case "disabled":
		line.Text = fmt.Sprintf("플러그인이 꺼져 있어 섹션 %d개를 못 보여 준다.", count)
		line.Action = &MissingAction{Label: "켜기", Command: "core.plugins.enable", Params: params}
	case "refused", "requires":
		line.Text = fmt.Sprintf("플러그인을 불러오지 못해 섹션 %d개를 못 보여 준다.", count)
		line.Action = &MissingAction{Label: "설치됨 보기", Command: "core.plugins.browse", Params: map[string]any{}}
	default:
		panic(fmt.Sprintf("missing line of plugin %s in state %q, which has no line", id, state.State))
	}
	return line
}

// missingNotices shows the warning of each missing plugin of a sidebar as a notice whose source is the sidebar, and withdraws the notice of
// a plugin that no longer has a warning (docs/spec/plugins.md#missing-plugins). The notice of a plugin is shown under its origin, so a
// redraw of the same plugin keeps one notice.
type missingNotices struct {
	store *ShownErrors
	// shown holds the notice ids of each sidebar by origin.
	shown map[string]map[string]string
}

// missingOriginPrefix is the prefix of the origin of a missing-plugin warning. Such a warning is a record of the notice center only: its
// sidebar shows it as its line at the top, so it takes no toast and no status line notice (docs/spec/notifications.md#sidebar-notice).
const missingOriginPrefix = "missing-plugin:"

// missingOrigin is the origin of the warning of a plugin in a sidebar (docs/spec/notifications.md#sidebar-notice).
func missingOrigin(sidebar, plugin string) string {
	return missingOriginPrefix + sidebar + ":" + plugin
}

// isMissingOrigin tells whether an origin belongs to a missing-plugin warning.
func isMissingOrigin(origin string) bool {
	return strings.HasPrefix(origin, missingOriginPrefix)
}

// ButtonLook is the look of a Button of the component set (.set-btn) in one variant and size: the edge, the fill and the label color, the
// layer that the pointer over it lays on the fill and the label color under the pointer (a zero color changes nothing), and its lengths.
// A zero Height leaves the height to the padding.
type ButtonLook struct {
	Edge, Fill, Ink, Hover, HoverInk              ui.Color
	Border, Radius, PadY, PadX, Height, Gap, Text float32
}

// paintButton gives the element of a button the look and returns the color of its label, which the pointer over it changes.
func paintButton(button ui.Element, look ButtonLook) ui.Color {
	fill, ink := look.Fill, look.Ink
	if button.Hovered() {
		if look.Hover.A > 0 {
			fill = over(fill, look.Hover)
		}
		if look.HoverInk.A > 0 {
			ink = look.HoverInk
		}
	}
	button.Padding(look.PadY, look.PadX).Border(look.Border, look.Edge).Radius(look.Radius).Background(fill).AlignItems(ui.Center)
	if look.Height > 0 {
		button.Height(look.Height)
	}
	return ink
}

// MissingLook is the look of the missing note of the design (.miss-note): the warning color, the text size of the card form, the gap
// between its icon, its text and its button, the size of the warn icon, the text size, the line height, the icon column and the margin
// under the note of the side form, the warn icon and the small secondary Button.
type MissingLook struct {
	Warn                                                     ui.Color
	Text, Gap, Icon, SideText, SideLine, SideCol, SideMargin float32
	Glyph                                                    *ui.SVG
	Button                                                   ButtonLook
}

// missingLabel is the text of the note of a line: the title and the text of the warning.
func missingLabel(line MissingLine) string {
	return line.Title + " " + line.Text
}

// missingNoteHeight is the height of the side form of the note of a line in a sidebar of width, without its margin: the row of the icon
// and the text, and the row of the button.
func missingNoteHeight(c *ui.Context, line MissingLine, look MissingLook, width float32) float32 {
	// A text element takes the whole points of its line height, as a line box of WebKit does, so the measure takes the same line.
	lineHeight := float32(math.Floor(float64(look.SideText*look.SideLine)+1e-3)) / look.SideText
	font := ui.Font{Family: c.Theme().Font, Size: look.SideText, Lang: c.Locale(), LineHeight: lineHeight}
	_, text := ui.ShapeRichTextWith([]ui.Span{{Text: missingLabel(line)}}, font, ui.TextShape{Direction: c.Direction(), Width: max(1, width-look.SideCol)}).Size()
	height := max(look.Icon, text)
	if line.Action != nil {
		height += look.Button.Height
	}
	return height
}

// drawMissingNote draws the warning of a missing plugin as the missing note of the design (.miss-note) under the element name with
// the item, and its button with the button item (docs/spec/plugins.md#missing-plugins). A set card draws the card form, the warn icon,
// the text and the button in one wrapping line; a sidebar draws the side form, the icon column beside the text, the button under the
// text and the margin SideMargin under the note.
func drawMissingNote(c *ui.Context, binder *Binder, name, item, buttonItem string, line MissingLine, look MissingLook, side bool) {
	label := missingLabel(line)
	icon := func() { ui.Icon(c, look.Glyph).Size(look.Icon, look.Icon).Shrink(0).TextColor(look.Warn) }
	button := func() {
		if line.Action == nil || !binder.Declares(line.Action.Command) {
			return
		}
		action := line.Action
		press := binder.Press(c, name, action.Command, buttonItem, action.Params).Role(ui.RoleButton).Shrink(0)
		ink := paintButton(press, look.Button)
		press.Label(action.Label).Children(func() {
			ui.Text(c, action.Label).NoWrap().FontSize(look.Button.Text).TextColor(ink)
		})
	}
	if !side {
		ui.Row(binder.Name(c, name, item)).FillWidth().Wrap().Gap(look.Gap).AlignItems(ui.Center).Role(ui.RoleStatus).Label(label).Children(func() {
			icon()
			ui.Text(c, label).FontSize(look.Text).TextColor(look.Warn).MinWidth(0).Shrink(1)
			button()
		})
		return
	}
	// The side form is the grid .missing-line--sidebar of the web host: the icon column SideCol wide and the text column, without gaps.
	ui.Column(binder.Name(c, name, item)).FillWidth().Shrink(0).Margin(0, 0, look.SideMargin, 0).Role(ui.RoleStatus).Label(label).Children(func() {
		ui.Row(c).FillWidth().AlignItems(ui.Start).Children(func() {
			ui.Box(c).Width(look.SideCol).Shrink(0).Children(icon)
			ui.Text(c, label).FontSize(look.SideText).LineHeight(look.SideLine).TextColor(look.Warn).MinWidth(0).Grow(1).Basis(0)
		})
		if line.Action != nil && binder.Declares(line.Action.Command) {
			ui.Row(c).FillWidth().Children(func() {
				ui.Box(c).Width(look.SideCol).Shrink(0)
				button()
			})
		}
	})
}

// drawMissingLines draws the warning of each missing plugin of the frame at the top of the sidebar, above its sections, as the side form
// of the missing note (docs/spec/plugins.md#missing-plugins).
func drawMissingLines(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics) {
	for _, line := range frame.MissingLines {
		item := frame.Sidebar + ":" + line.Plugin
		drawMissingNote(c, binder, "core.sidebar.missing", item, item, line, metrics.Missing, true)
	}
}

// missingRoom is the room that the warning lines of the frame take at the top of a sidebar of width: each note and its margin.
func missingRoom(c *ui.Context, frame SidebarFrame, metrics SidebarMetrics, width float32) float32 {
	var room float32
	for _, line := range frame.MissingLines {
		room += missingNoteHeight(c, line, metrics.Missing, width) + metrics.Missing.SideMargin
	}
	return room
}

// reconcile shows the warning of each line of the sidebar and withdraws the notice of each origin of the sidebar that has no line now. The
// card of a window sidebar is empty.
func (m *missingNotices) reconcile(sidebar, card string, lines []MissingLine) {
	next := make(map[string]string, len(lines))
	for _, line := range lines {
		origin := missingOrigin(sidebar, line.Plugin)
		fields := noticeFields{Kind: "warning", Title: line.Title, Text: line.Text}
		if line.Action != nil {
			action := NoticeAction{Label: line.Action.Label, Command: line.Action.Command, Params: line.Action.Params}
			fields.Action = &action
		}
		next[origin] = m.store.NotifyFrom(origin, fields, NoticeSource{Kind: "sidebar", Card: card, Sidebar: sidebar, Plugin: line.Plugin})
	}
	for origin, id := range m.shown[sidebar] {
		if _, ok := next[origin]; !ok {
			m.store.WithdrawNotice(id)
		}
	}
	m.shown[sidebar] = next
}

// drawSidebarNotice draws the notice of a sidebar in its status line: the title and the text, the first action and the close control, as the
// card notice line draws them (docs/spec/notifications.md#sidebar-notice).
func drawSidebarNotice(c *ui.Context, binder *Binder, notice *errorToast, metrics SidebarMetrics) {
	theme := c.Theme()
	label := notice.title
	if notice.text != "" {
		label += " · " + notice.text
	}
	ui.Text(c, "●").SingleLine().FontSize(metrics.StatusText).TextColor(metrics.Warn)
	ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Grow(1).FontSize(metrics.StatusText).TextColor(metrics.Warn)
	if len(notice.actions) > 0 && binder.Declares(notice.actions[0].Command) {
		action := notice.actions[0]
		binder.Press(c, "core.notices.action", action.Command, notice.id, action.Params).Role(ui.RoleButton).Children(func() {
			ui.Text(c, action.Label).NoWrap().FontSize(metrics.StatusText).TextColor(theme.Text)
		})
	}
	binder.Press(c, "core.notices.close", "core.notices.close", notice.id, map[string]any{"id": notice.id}).Role(ui.RoleButton).Label("닫기").Children(func() {
		ui.Text(c, "×").NoWrap().FontSize(metrics.StatusText).TextColor(theme.Text)
	})
}

// missingPluginLine returns the state of a plugin for its missing-plugin line: its name and its row state in the plugin status of the
// host. A plugin that neither the catalog nor the installed plugins list has no row, and its name is its id.
func (s *Shell) missingPluginLine(id string) PluginLine {
	for _, row := range s.pluginOperations.Status().Plugins {
		if row.ID == id {
			return PluginLine{Name: row.Name, State: row.State}
		}
	}
	return PluginLine{Name: id}
}

// sectionOf returns the loaded section of the frame with the id.
func sectionOf(frame SidebarFrame, id string) (SidebarSection, bool) {
	for _, section := range frame.Sections {
		if section.ID == id {
			return section, true
		}
	}
	return SidebarSection{}, false
}
