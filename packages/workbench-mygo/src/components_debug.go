package workbench

import (
	"strconv"

	"github.com/egoist/mygo/ui"
)

// The components of the debug view (F1290-15): each one draws one object of the view, and the page functions of debug_screen.go
// compose them. A page draws no element of its own, so every visible object of the view is an instance of a component.

// debugWithout is the choice of a comparison with no state file.
const debugWithout = "비교 안 함"

// drawDebugScrim draws the full-window scrim of the view, which owns the modal focus scope, and returns it.
func drawDebugScrim(c *ui.Context, binder *Binder, st DebugStyle, children func()) ui.Element {
	return binder.Watched(ui.Box(binder.Name(c, "core.debug.scrim", ""))).Absolute().Left(0).Top(0).Right(0).Bottom(0).Column().AlignItems(ui.Center).Padding(st.Top, 0, 0, 0).Background(st.Scrim).KeepAll().Modal().Role(ui.RoleGroup).Label(debugName).Children(children)
}

// drawDebugCard draws the card of the view. The card takes the focus of the dialog, so a key presses no control before Tab or a press
// reaches one.
func drawDebugCard(c *ui.Context, binder *Binder, view DebugView, children func()) {
	st := view.Style
	ui.Column(binder.Name(c, "core.debug.card", "")).Focusable().FocusRing(false).Width(view.CardWidth).MaxHeight(view.CardMaxHeight).Background(st.Card).Border(st.Border, st.Edge).Radius(st.Radius).Clip().LineHeight(st.LineHeight).
		Shadow(0, st.ShadowY, st.ShadowBlur, 0, ui.RGBA(0, 0, 0, st.ShadowAlpha)).Role(ui.RoleDialog).Label(debugName).Children(children)
}

// drawDebugHead draws the head row of the card, which holds its title and its close control.
func drawDebugHead(c *ui.Context, st DebugStyle, children func()) {
	ui.Row(c).FillWidth().Height(st.HeadH).Shrink(0).Padding(0, st.HeadPadEnd, 0, st.HeadPadStart).Gap(st.HeadGap).AlignItems(ui.Center).
		BorderWidth(0, 0, st.Border, 0).BorderColor(st.Edge).Cursor(ui.CursorGrab).Children(children)
}

// drawDebugTitle draws the title of the card.
func drawDebugTitle(c *ui.Context, st DebugStyle) {
	ui.Text(c, debugName).Grow(1).FontSize(st.TextControl).TextColor(st.Fg)
}

// drawDebugScroll draws the scroll area of the card, which tracks the scroll position when the view holds one.
func drawDebugScroll(c *ui.Context, view DebugView, children func()) {
	pane := ui.Scroll(c).Grow(1).FillWidth()
	if view.Scroll != nil {
		pane = pane.TrackScroll(view.Scroll)
	}
	pane.Children(children)
}

// drawDebugBody draws the padded column of the scroll area.
func drawDebugBody(c *ui.Context, st DebugStyle, children func()) {
	ui.Column(c).FillWidth().Padding(st.PaneTop, st.PanePadX, st.PaneBottom, st.PanePadX).Children(children)
}

// drawDebugCaption draws the caption that describes the list of files.
func drawDebugCaption(c *ui.Context, st DebugStyle, text string) {
	ui.Text(c, text).Wrap().LineHeight(st.LineHeight).FontSize(st.TextSmall).TextColor(st.Muted).Margin(0, 0, st.CaptionGap, 0)
}

// drawDebugButton draws a button of the view, the .ui-button of packages/workbench/app.css.
func drawDebugButton(c *ui.Context, binder *Binder, st DebugStyle, name, command, item, label string, params any) ui.Element {
	button := binder.Press(c, name, command, item, params)
	edge := st.Edge
	if button.Hovered() {
		edge = st.Rail
	}
	button.Padding(st.FieldPadY, st.Space3).Border(st.Border, edge).Radius(st.ButtonRadius).Background(st.Background).Center().Label(label).Children(func() {
		ui.Text(c, label).FontSize(st.TextControl).TextColor(st.Fg)
	})
	return button
}

// drawDebugBar draws the head of a shown file, the .dbg-card__bar of packages/workbench/app.css: it stays at the top of the pane.
func drawDebugBar(c *ui.Context, st DebugStyle, children func()) {
	ui.Row(c).FillWidth().Sticky().Top(0).Gap(st.BarGap).AlignItems(ui.Center).MinHeight(st.RowH).Padding(st.Space1, 0).Margin(0, 0, st.Space3, 0).Background(st.Card).Children(children)
}

// drawDebugPath draws the name in a bar, the .dbg-card__path of packages/workbench/app.css.
func drawDebugPath(c *ui.Context, st DebugStyle, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").FontSize(st.TextControl).TextColor(st.Fg)
}

// drawDebugNote draws a short muted note.
func drawDebugNote(c *ui.Context, st DebugStyle, text string) {
	ui.Text(c, text).FontSize(st.TextSmall).TextColor(st.Muted)
}

// drawDebugNamedNote draws a short muted note whose text is its accessible label.
func drawDebugNamedNote(c *ui.Context, st DebugStyle, text string) {
	ui.Text(c, text).Label(text).FontSize(st.TextSmall).TextColor(st.Muted)
}

// drawDebugActionRow draws the row of the actions of the list.
func drawDebugActionRow(c *ui.Context, st DebugStyle, children func()) {
	ui.Row(c).Gap(st.ActionsGap).Wrap().Margin(0, 0, st.ActionsMargin, 0).Children(children)
}

// drawDebugProgress draws the progress of a save of the logs folder with its written and total megabytes.
func drawDebugProgress(c *ui.Context, binder *Binder, st DebugStyle, operation *DebugOperation) {
	ui.Row(c).FillWidth().Gap(st.Space2).AlignItems(ui.Center).Margin(0, 0, st.Space2, 0).Children(func() {
		drawDebugProgressBar(c, binder, st, float32(operation.Written)/float32(max(1, operation.Total)))
		ui.Text(c, megabytes(operation.Written)+" / "+megabytes(operation.Total)+" MB").FontSize(st.TextSmall).TextColor(st.Muted)
	})
}

// drawDebugProgressBar draws the bar of a save, the Progress of the page (.set-progress), as the bar of a notice entry: the track
// with the done part of fraction, with the role and the range of a progress bar.
func drawDebugProgressBar(c *ui.Context, binder *Binder, st DebugStyle, fraction float32) {
	fraction = min(max(fraction, 0), 1)
	ui.Row(binder.Name(c, "core.debug.progress", "")).Grow(1).Height(st.ProgressH).Background(st.ProgressTrack).Radius(st.ProgressRadius).Clip().
		Role(ui.RoleProgress).Range(0, 1, float64(fraction)).Children(func() {
		ui.Box(c).Grow(fraction).Height(st.ProgressH).Background(st.ProgressDone).Radius(st.ProgressRadius)
		ui.Box(c).Grow(1 - fraction)
	})
}

// drawDebugFileRow draws a file of the list with its name, its size and modification time, and its actions.
func drawDebugFileRow(c *ui.Context, binder *Binder, st DebugStyle, file DebugEntry, hasState bool) {
	ui.Row(binder.Name(c, "core.debug.file", file.Path)).FillWidth().Gap(st.RowGap).MinHeight(st.RowH).AlignItems(ui.Center).Role(ui.RoleRow).Label(file.Path).Children(func() {
		drawDebugPath(c, st, file.Path)
		drawDebugNote(c, st, sizeText(file.Size)+" · "+TimeText(file.Modified, c.Locale()))
		drawDebugFileActions(c, binder, st, file.Path, hasState)
	})
}

// drawDebugFileActions draws the three columns of actions of a file. The columns stay in place on a row without the state of a file.
func drawDebugFileActions(c *ui.Context, binder *Binder, st DebugStyle, path string, hasState bool) {
	params := map[string]any{"path": path}
	ui.Row(c).Gap(st.Space2).Shrink(0).Children(func() {
		if hasState {
			drawDebugButton(c, binder, st, "core.debug.state", "core.debug.state", path, "상태", params).Width(st.ActW)
		} else {
			drawDebugSpacer(c, st)
		}
		drawDebugButton(c, binder, st, "core.debug.view", "core.debug.view", path, "보기", params).Width(st.ActW)
		drawDebugButton(c, binder, st, "core.debug.save", "core.debug.save", path, "저장", params).Width(st.ActW)
	})
}

// drawDebugSpacer draws the empty column that keeps the place of the state action.
func drawDebugSpacer(c *ui.Context, st DebugStyle) {
	ui.Box(c).Width(st.ActW)
}

// drawDebugImage draws an image file of the view.
func drawDebugImage(c *ui.Context, binder *Binder, st DebugStyle, file DebugShown) {
	ui.Image(binder.Name(c, "core.debug.image", ""), file.Image).Border(st.Border, st.Edge).Radius(st.ButtonRadius).Role(ui.RoleImage).Label(file.Path)
}

// drawDebugFileText draws the text of a shown file. A tail view reveals the end of the text in this frame.
func drawDebugFileText(c *ui.Context, binder *Binder, st DebugStyle, file DebugShown, textTail bool) {
	text := st.mono(ui.Text(binder.Name(c, "core.debug.text", ""), file.Text).Label(file.Text)).TextColor(st.Fg)
	if textTail {
		// The framework resolves the semantic end against this frame's actual
		// layout. No estimated height or synthetic scroll offset is published.
		text.ScrollIntoView(ui.ScrollIntoViewOptions{Block: ui.ScrollEnd})
	}
}

// drawDebugLineText draws one line of a state file or of a difference.
func drawDebugLineText(c *ui.Context, st DebugStyle, line string) {
	st.mono(ui.Text(c, line).Label(line)).TextColor(st.Fg)
}

// drawDebugCompare draws the choice of the state file that the shown state file is compared with.
func drawDebugCompare(c *ui.Context, binder *Binder, st DebugStyle, with *string, files []string) {
	ui.Box(c).AlignSelf(ui.Start).Margin(0, 0, st.Space3, 0).Role(ui.RoleGroup).Label("비교할 상태 파일").Children(func() {
		run := binder.Control(c, "core.debug.state.with", "core.debug.state.compare", "")
		if st.Plain.drawSelect(c, binder, "core.debug.state.with", "비교할 상태 파일", with, append([]string{debugWithout}, files...)) {
			chosen := *with
			if chosen == debugWithout {
				chosen = ""
			}
			run(map[string]any{"with": chosen})
		}
	})
}

// drawDebugGroup draws a labelled group column of the view.
func drawDebugGroup(c *ui.Context, label string, children func()) {
	ui.Column(c).FillWidth().Role(ui.RoleGroup).Label(label).Children(children)
}

// drawDebugSaveRow draws the save action of the selected timeline rows with its warning.
func drawDebugSaveRow(c *ui.Context, binder *Binder, st DebugStyle) {
	ui.Row(c).FillWidth().Gap(st.Space2).AlignItems(ui.Center).Children(func() {
		drawDebugButton(c, binder, st, "core.debug.timeline.save", "core.debug.timeline.save", "", "선택한 행 저장", nil)
		drawDebugNamedNote(binder.Name(c, "core.debug.timeline.warning", ""), st, selectionWarning)
	})
}

// drawDebugTimelineRow draws a row of the timeline: its selection and context controls and its text.
func drawDebugTimelineRow(c *ui.Context, binder *Binder, st DebugStyle, index int, row DebugRow) {
	ui.Row(c).FillWidth().Gap(st.Space2).Children(func() {
		mark, label := "○", "행 선택"
		if row.Selected {
			mark, label = "●", "행 선택 해제"
		}
		item := strconv.Itoa(index)
		drawDebugButton(c, binder, st, "core.debug.timeline.select", "core.debug.timeline.select", item, mark, map[string]any{"row": index, "selected": !row.Selected}).Label(label)
		drawDebugButton(c, binder, st, "core.debug.timeline.context", "core.debug.timeline.context", item, "주변", map[string]any{"row": index}).Label("행 주변 보기")
		drawDebugRowText(binder.Name(c, "core.debug.timeline.row", item), st, row)
	})
}

// drawDebugRowText draws the text line of a timeline row: a context row is muted, and a selected row is bold.
func drawDebugRowText(c *ui.Context, st DebugStyle, row DebugRow) {
	line := st.mono(ui.Text(c, row.Line).Label(row.Line)).Grow(1).TextColor(st.Fg)
	if row.Context {
		line.TextColor(st.Muted)
	}
	if row.Selected {
		line.Bold()
	}
}

// drawDebugFilterRow draws the wrapping row of the filter controls of the timeline.
func drawDebugFilterRow(c *ui.Context, st DebugStyle, children func()) {
	ui.Row(c).FillWidth().Gap(st.Space2).Wrap().Margin(0, 0, st.Space3, 0).Children(children)
}

// drawDebugFilterSelect draws a select of a filter member of the timeline.
func drawDebugFilterSelect(c *ui.Context, binder *Binder, st DebugStyle, member, name, label, value string, options []string) {
	ui.Box(c).Role(ui.RoleGroup).Label(label).Children(func() {
		run := binder.Control(c, "core.debug.timeline."+name, "core.debug.timeline.filter", "")
		if st.Plain.drawSelect(c, binder, "core.debug.timeline."+name, label, &value, options) {
			run(map[string]any{member: value})
		}
	})
}

// drawDebugFilterField draws a text field of a filter member. It runs the filter when the field submits or loses the focus, as
// the change of an input does, so a query does not run for each key.
func drawDebugFilterField(c *ui.Context, binder *Binder, st DebugStyle, timeline DebugTimeline, member, name, label, value string) {
	text, drafted := timeline.Drafts[member]
	if !drafted {
		text = value
	}
	run := binder.Control(c, "core.debug.timeline."+name, "core.debug.timeline.filter", "")
	field := st.Plain.field(c, binder.Bound(ui.TextInputBase(c, &text), "core.debug.timeline."+name)).Placeholder(label).Label(label).Grow(1)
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
	// ProgressTrack, ProgressDone, ProgressH and ProgressRadius are the look of the bar of a save, the bar of a notice entry
	// (NoticeProgressLook, notice-prog-h and notice-prog-radius).
	ProgressTrack, ProgressDone ui.Color
	ProgressH, ProgressRadius   float32
	Plain                       PlainControls
	Close                       func(c *ui.Context, button ui.Element, title string)
}
