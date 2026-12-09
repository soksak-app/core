package workbench

import (
	"strconv"

	"github.com/egoist/mygo/ui"
)

// The components of the debug view (F1290-15): each one draws one object of the view, and the page functions of debug_screen.go
// compose them. A page draws no element of its own, so every visible object of the view is an instance of a component.

// drawDebugScrim draws the full-window scrim of the view, which owns the modal focus scope, and returns it.
func (s *Shell) drawDebugScrim(c *ui.Context, st DebugStyle, children func()) ui.Element {
	return s.binder.Watched(ui.Box(s.binder.Name(c, "core.debug.scrim", ""))).Absolute().Left(0).Top(0).Right(0).Bottom(0).Column().AlignItems(ui.Center).Padding(st.Top, 0, 0, 0).Background(st.Scrim).KeepAll().Modal().Role(ui.RoleGroup).Label(debugName).Children(children)
}

// drawDebugCard draws the card of the view. The card takes the focus of the dialog, so a key presses no control before Tab or a press
// reaches one.
func (s *Shell) drawDebugCard(c *ui.Context, st DebugStyle, view DebugView, children func()) {
	ui.Column(s.binder.Name(c, "core.debug.card", "")).Focusable().FocusRing(false).Width(view.CardWidth).MaxHeight(view.CardMaxHeight).Background(st.Card).Border(st.Border, st.Edge).Radius(st.Radius).Clip().LineHeight(st.LineHeight).
		Shadow(0, st.ShadowY, st.ShadowBlur, 0, ui.RGBA(0, 0, 0, st.ShadowAlpha)).Role(ui.RoleDialog).Label(debugName).Children(children)
}

// drawDebugScroll draws the scroll area of the card, which tracks the scroll position when the view holds one.
func (s *Shell) drawDebugScroll(c *ui.Context, view DebugView, children func()) {
	pane := ui.Scroll(c).Grow(1).FillWidth()
	if view.Scroll != nil {
		pane = pane.TrackScroll(view.Scroll)
	}
	pane.Children(children)
}

// drawDebugBody draws the padded column of the scroll area.
func (s *Shell) drawDebugBody(c *ui.Context, st DebugStyle, children func()) {
	ui.Column(c).FillWidth().Padding(st.PaneTop, st.PanePadX, st.PaneBottom, st.PanePadX).Children(children)
}

// generated:begin debugCaption by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugCaption draws the caption that describes the list of the diagnostic files, showing text in the color muted. It is no element.
func (s *Shell) debugCaption(c *ui.Context, text string) {
	ui.Text(c, text).Padding(0, 0, s.step("u-6"), 0).Wrap().FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).TextColor(s.palette.Muted)
}

// generated:end debugCaption

// drawDebugButton draws a button of the view, the .ui-button of packages/workbench/app.css.
func (s *Shell) drawDebugButton(c *ui.Context, st DebugStyle, name, command, item, label string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params)
	edge := st.Edge
	if button.Hovered() {
		edge = st.Rail
	}
	button.Padding(st.FieldPadY, st.Space3).Border(st.Border, edge).Radius(st.ButtonRadius).Background(st.Background).Center().Label(label).Children(func() {
		ui.Text(c, label).FontSize(st.TextControl).TextColor(st.Fg)
	})
	return button
}

// generated:begin debugBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugBar draws the head of a shown file, a state file or the timeline, which stays at the top of the scrolling pane: a row of no element
// name, and items draws its items.
func (s *Shell) debugBar(c *ui.Context, items func()) {
	ui.Row(c).Padding(s.step("u-2"), 0, s.step("u-8"), 0).FillWidth().Sticky().Top(0).MinHeight(s.metrics.dbgRowH).AlignItems(ui.Center).Gap(s.metrics.dbgBarGap).Background(s.palette.Card).Children(items)
}

// generated:end debugBar

// generated:begin debugNote by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugNote draws a short muted note of the view: the facts of a file, the cut mark, the omitted rows or the warning of a selection,
// showing text in the color muted. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) debugNote(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().FontSize(s.step("size-small")).TextColor(s.palette.Muted)
}

// generated:end debugNote

// generated:begin debugPath by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugPath draws the one-line name of a file in a file row or in the bar of a shown file or state file, cut with an ellipsis where its row
// ends, showing text in the color fg. It is no element.
func (s *Shell) debugPath(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textControl()).TextColor(s.palette.Fg)
}

// generated:end debugPath

// generated:begin debugTitle by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugTitle draws the title in the head of the debug card, cut with an ellipsis before the close button, showing text in the color fg. It
// is no element.
func (s *Shell) debugTitle(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textControl()).TextColor(s.palette.Fg)
}

// generated:end debugTitle

// drawDebugProgress draws the progress of a save of the logs folder with its written and total megabytes.
func (s *Shell) drawDebugProgress(c *ui.Context, st DebugStyle, operation *DebugOperation) {
	ui.Row(c).FillWidth().Gap(st.Space2).AlignItems(ui.Center).Margin(0, 0, st.Space2, 0).Children(func() {
		ui.Progress(s.binder.Name(c, "core.debug.progress", ""), float64(operation.Written)/float64(max(1, operation.Total))).Grow(1)
		ui.Text(c, megabytes(operation.Written)+" / "+megabytes(operation.Total)+" MB").FontSize(st.TextSmall).TextColor(st.Muted)
	})
}

// drawDebugFileRow draws a file of the list with its name, its size and modification time, and its three action columns, which stay in
// place on a row without the state of a file, whose first column is empty.
func (s *Shell) drawDebugFileRow(c *ui.Context, st DebugStyle, file DebugEntry, hasState bool) {
	params := map[string]any{"path": file.Path}
	ui.Row(s.binder.Name(c, "core.debug.file", file.Path)).FillWidth().Gap(st.RowGap).MinHeight(st.RowH).AlignItems(ui.Center).Role(ui.RoleRow).Label(file.Path).Children(func() {
		s.debugPath(c, file.Path)
		s.debugNote(c, "", sizeText(file.Size)+" · "+TimeText(file.Modified, c.Locale()))
		s.debugFileActions(c, func() {
			if hasState {
				s.drawDebugButton(c, st, "core.debug.state", "core.debug.state", file.Path, "상태", params).Width(st.ActW)
			} else {
				ui.Box(c)
			}
			s.drawDebugButton(c, st, "core.debug.view", "core.debug.view", file.Path, "보기", params).Width(st.ActW)
			s.drawDebugButton(c, st, "core.debug.save", "core.debug.save", file.Path, "저장", params).Width(st.ActW)
		})
	})
}

// generated:begin debugImage by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugImage draws an image file that the view shows, at most as wide as the view, with the edge line and the corner r-2. It is the element
// name with the role image, named label.
func (s *Shell) debugImage(c *ui.Context, name, label string, source ui.ImageSource) {
	ui.Image(s.binder.Name(c, name, ""), source).MaxWidthPercent(100).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.step("r-2")).Role(ui.RoleImage).Label(label)
}

// generated:end debugImage

// generated:begin debugFileText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFileText draws the text of a shown file, its lines as the file holds them, each wrapped anywhere, selectable, showing text in the
// color fg. It is the element name.
func (s *Shell) debugFileText(c *ui.Context, name, text string) ui.Element {
	return ui.Text(s.binder.Name(c, name, ""), text).Wrap().MinWidth(0).Shrink(1).Selectable().SelectionColor(mixed(s.palette.Focus, s.palette.Bg, s.chromePercent("rename-selection-mix"))).Font(s.fontStack("mono-system")).FontSize(s.textSmall()).TextColor(s.palette.Fg).Label(text)
}

// generated:end debugFileText

// generated:begin debugTimelineRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugTimelineRow draws a row of the timeline: the select mark button, the context button and the row text, aligned at their top so a long
// row text wraps beside the buttons: a row of no element name, and items draws its items.
func (s *Shell) debugTimelineRow(c *ui.Context, items func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Start).Gap(s.step("u-4")).Children(items)
}

// generated:end debugTimelineRow

// generated:begin debugHead by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugHead draws the head of the debug card: the title and the close control on one line over the edge line, a handle that drags the card:
// a row of no element name, and items draws its items.
func (s *Shell) debugHead(c *ui.Context, items func()) {
	ui.Row(c).Shrink(0).Padding(0, s.metrics.setCardHeadPadEnd, 0, s.metrics.setCardHeadPadStart).FillWidth().Height(s.metrics.setCardHeadH).AlignItems(ui.Center).Gap(s.metrics.setCardHeadGap).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Edge).Cursor(ui.CursorGrab).Children(items)
}

// generated:end debugHead

// generated:begin debugActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugActions draws the actions of the list of the files, which break into lines at their own width: a row of no element name, and items
// draws its items.
func (s *Shell) debugActions(c *ui.Context, items func()) {
	ui.Row(c).Padding(0, 0, s.metrics.setActionsMargin, 0).Wrap().Gap(s.metrics.setActionsGap).Children(items)
}

// generated:end debugActions

// generated:begin debugFileActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFileActions draws the three action columns of a file row, each w-action wide, so the view and save actions stay in place on a row
// without a state file: a row of no element name, and items draws its items.
func (s *Shell) debugFileActions(c *ui.Context, items func()) {
	ui.Grid(c).ColumnTracks(ui.Fixed(s.step("w-action")), ui.Fixed(s.step("w-action")), ui.Fixed(s.step("w-action"))).Shrink(0).Gap(s.step("u-4")).Children(items)
}

// generated:end debugFileActions

// generated:begin debugSaveRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugSaveRow draws the save row of the timeline: the save action of the selected rows and its warning: a row of no element name, and
// items draws its items.
func (s *Shell) debugSaveRow(c *ui.Context, items func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end debugSaveRow

// generated:begin debugRows by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugRows draws a group of lines of the view: the differences or the tree of a state file, or the rows of the timeline, in the small mono
// text as the element name, which is also its label: a row, and items draws its items.
func (s *Shell) debugRows(c *ui.Context, name string, items func()) {
	ui.Column(s.binder.Name(c, name, "")).FillWidth().Role(ui.RoleGroup).Label(name).Children(items)
}

// generated:end debugRows

// drawDebugLineText draws one line of a state file or of a difference.
func (s *Shell) drawDebugLineText(c *ui.Context, st DebugStyle, line string) {
	st.mono(ui.Text(c, line).Label(line)).TextColor(st.Fg)
}

// generated:begin debugChoiceRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugChoiceRow draws the row of the choice of the compared state file, as wide as the view, u-6 above the differences: a row of no
// element name, and items draws its items.
func (s *Shell) debugChoiceRow(c *ui.Context, items func()) {
	ui.Row(c).Padding(0, 0, s.step("u-6"), 0).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end debugChoiceRow

// drawDebugTimelineRow draws a row of the timeline: its selection and context controls and its text.
func (s *Shell) drawDebugTimelineRow(c *ui.Context, st DebugStyle, index int, row DebugRow) {
	s.debugTimelineRow(c, func() {
		mark, label := "○", "행 선택"
		if row.Selected {
			mark, label = "●", "행 선택 해제"
		}
		item := strconv.Itoa(index)
		s.drawDebugButton(c, st, "core.debug.timeline.select", "core.debug.timeline.select", item, mark, map[string]any{"row": index, "selected": !row.Selected}).Label(label)
		s.drawDebugButton(c, st, "core.debug.timeline.context", "core.debug.timeline.context", item, "주변", map[string]any{"row": index}).Label("행 주변 보기")
		s.drawDebugRowText(s.binder.Name(c, "core.debug.timeline.row", item), st, row)
	})
}

// drawDebugRowText draws the text line of a timeline row: a context row is muted, and a selected row is bold.
func (s *Shell) drawDebugRowText(c *ui.Context, st DebugStyle, row DebugRow) {
	line := st.mono(ui.Text(c, row.Line).Label(row.Line)).Grow(1).TextColor(st.Fg)
	if row.Context {
		line.TextColor(st.Muted)
	}
	if row.Selected {
		line.Bold()
	}
}

// generated:begin debugFilterRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFilterRow draws the wrapping row of the controls of the timeline filter, whose items share its lines: a row of no element name, and
// items draws its items.
func (s *Shell) debugFilterRow(c *ui.Context, items ...func()) {
	ui.Row(c).Padding(0, 0, s.step("u-6"), 0).FillWidth().Wrap().AlignItems(ui.Center).Gap(s.step("u-4")).Children(func() {
		basis := s.step("w-sort")
		for _, item := range items {
			ui.Box(c).Basis(basis).Grow(1).Shrink(1).MinWidth(0).Children(item)
		}
	})
}

// generated:end debugFilterRow

// drawDebugFilterField draws a text field of a filter member. It runs the filter when the field submits or loses the focus, as
// the change of an input does, so a query does not run for each key.
func (s *Shell) drawDebugFilterField(c *ui.Context, st DebugStyle, timeline DebugTimeline, member, name, label, value string) {
	text, drafted := timeline.Drafts[member]
	if !drafted {
		text = value
	}
	run := s.binder.Control(c, "core.debug.timeline."+name, "core.debug.timeline.filter", "")
	// The field is controlsTextInput of docs/spec/components/controls.json, hinted and labelled by its member, filling its line of the
	// wrapping filter row.
	field := s.controlsTextInput(c, "core.debug.timeline."+name, &text, label, label, false, false, false, false, 0, 0)
	if field.Changed() {
		timeline.Drafts[member] = text
		drafted = true
	}
	if drafted && (field.Submitted() || !field.Focused()) {
		delete(timeline.Drafts, member)
		run(map[string]any{member: text})
	}
}

// mono draws the text of a file or a row, the .dbg-card__text and .dbg-card__rows of packages/workbench/app.css.
func (st DebugStyle) mono(text ui.Element) ui.Element {
	return text.Wrap().Selectable().Font(debugMonoFont).FontSize(st.TextSmall).LineHeight(st.LineHeight)
}

// DebugStyle is the look of the card: the colors of the theme, the chrome metrics of workbench.json that .set-card and .dbg-card of
// packages/workbench/app.css name, and the drawing of the close switch.
type DebugStyle struct {
	Card, Background, Edge, Rail, Fg, Muted, Scrim               ui.Color
	Border, Radius, ButtonRadius, Top                            float32
	HeadH, HeadGap, HeadPadStart, HeadPadEnd                     float32
	ShadowY, ShadowBlur, ShadowAlpha                             float32
	PanePadX, PaneTop, PaneBottom                                float32
	RowGap, RowH, ActW, BarGap, CaptionGap                       float32
	ActionsGap, ActionsMargin, FieldPadY, Space1, Space2, Space3 float32
	LineHeight, TextControl, TextSmall                           float32
	Close                                                        func(c *ui.Context, button ui.Element, title string)
}
