package workbench

import (
	"strconv"

	"github.com/egoist/mygo/ui"
)

// The components of the debug view (F1290-15): each one draws one object of the view, and the page functions of debug_screen.go
// compose them. A page draws no element of its own, so every visible object of the view is an instance of a component.

// generated:begin debugScrim by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugScrim draws the layer of the debug view over the window, which dims what lies under it, keeps the modal focus and holds the card
// set-card-top below its top in its middle as the element name labelled by label: a row, and card draws its items. It returns the row,
// which its caller places.
func (s *Shell) debugScrim(c *ui.Context, name, label string, card func()) ui.Element {
	return s.binder.Watched(ui.Column(s.binder.Name(c, name, ""))).Absolute().Left(0).Top(0).Right(0).Bottom(0).Padding(s.metrics.setCardTop, 0, 0, 0).AlignItems(ui.Center).Background(ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("scrim-alpha", "")))).KeepAll().Modal().Role(ui.RoleGroup).Label(label).Children(card)
}

// generated:end debugScrim

// generated:begin debugCard by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugCard draws the dialog card of the debug view, its head over its scrolling pane, at most set-card-max-h of the window high as the
// element name labelled by label: a row, and parts draws its items.
func (s *Shell) debugCard(c *ui.Context, name, label string, parts func()) {
	ui.Column(s.binder.Name(c, name, "")).MaxHeight(s.windowShare(c, "set-card-max-h")).Width(s.step("w-debug-card")).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.radiusRatio("r-sm-ratio")).Shadow(0, s.metrics.setCardShadowY, s.metrics.setCardShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-card-shadow-opacity", "")))).Clip().LineHeight(float32(s.options.Declared.ChromeNumber("line-height", ""))).Focusable().FocusRing(false).Role(ui.RoleDialog).Label(label).Children(parts)
}

// generated:end debugCard

// generated:begin debugCaption by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugCaption draws the caption that describes the list of the diagnostic files, showing text in the color muted. It is no element.
func (s *Shell) debugCaption(c *ui.Context, text string) {
	ui.Text(c, text).Padding(0, 0, s.step("u-6"), 0).Wrap().Font(s.fontToken("font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end debugCaption

// generated:begin debugBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugBar draws the head of a shown file, a state file or the timeline, which stays at the top of the scrolling pane: a row of no element
// name, and items draws its items.
func (s *Shell) debugBar(c *ui.Context, items func()) {
	ui.Row(c).MinHeight(s.metrics.dbgRowH).Sticky().Top(0).Padding(s.step("u-2"), 0, s.step("u-8"), 0).FillWidth().AlignItems(ui.Center).Gap(s.metrics.dbgBarGap).Background(s.palette.Card).Children(items)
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
	ui.Text(at, text).Shrink(0).SingleLine().Font(s.fontToken("font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end debugNote

// generated:begin debugPath by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugPath draws the one-line name of a file in a file row or in the bar of a shown file or state file, cut with an ellipsis where its row
// ends, showing text in the color fg. It is no element.
func (s *Shell) debugPath(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textControl() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end debugPath

// generated:begin debugTitle by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugTitle draws the title in the head of the debug card, cut with an ellipsis before the close button, showing text in the color fg. It
// is no element.
func (s *Shell) debugTitle(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textControl() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end debugTitle
// generated:begin debugActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugActions draws the row of the actions of the list of the diagnostic files, which starts a new line when its buttons do not fit: a row
// of no element name, and buttons draws its items.
func (s *Shell) debugActions(c *ui.Context, buttons func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Margin(0, 0, s.metrics.setActionsMargin, 0).AlignItems(ui.Stretch).Gap(s.metrics.setActionsGap).Children(buttons)
}

// generated:end debugActions
// generated:begin debugSaveRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugSaveRow draws the row of the save button of the selected timeline rows and its warning: a row of no element name, and items draws
// its items.
func (s *Shell) debugSaveRow(c *ui.Context, items func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end debugSaveRow
// generated:begin debugRows by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugRows draws a group of lines of the view in the mono text: the differences of a state file, its tree or the rows of the timeline as
// the element name labelled by label: a row, and lines draws its items.
func (s *Shell) debugRows(c *ui.Context, name, label string, lines func()) {
	ui.Column(s.binder.Name(c, name, "")).FillWidth().Role(ui.RoleGroup).Label(label).Children(lines)
}

// generated:end debugRows
// generated:begin debugFileActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFileActions draws the three action columns of a file row, each dbg-act-w wide, that stay in their place on a row without a state
// file: a row of no element name, and actions draws its items.
func (s *Shell) debugFileActions(c *ui.Context, actions func()) {
	ui.Grid(c).ColumnTracks(ui.Fixed(s.metrics.dbgActW), ui.Fixed(s.metrics.dbgActW), ui.Fixed(s.metrics.dbgActW)).Shrink(0).Gap(s.step("u-4")).Children(actions)
}

// generated:end debugFileActions
// generated:begin debugFileSpace by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFileSpace draws the empty column of the state action of a file row without a state file.
func debugFileSpace(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end debugFileSpace
// generated:begin debugFileRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFileRow draws a file of the list of the view: its name, its size and time and its three actions, one cell each as the element name
// labelled by label of the item item: a row, and cells draws its items.
func (s *Shell) debugFileRow(c *ui.Context, name, item, label string, cells func()) {
	ui.Grid(s.binder.Name(c, name, item)).ColumnTracks(ui.Fr(1), ui.FitContent(), ui.FitContent()).MinHeight(s.metrics.dbgRowH).FillWidth().AlignItems(ui.Center).Gap(s.metrics.dbgRowGap).Role(ui.RoleRow).Label(label).Children(cells)
}

// generated:end debugFileRow
// generated:begin debugHead by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugHead draws the head row of the debug card: its title and its close control over the edge line: a row of no element name, and items
// draws its items.
func (s *Shell) debugHead(c *ui.Context, items func()) {
	ui.Row(c).Height(s.metrics.setCardHeadH).Shrink(0).Padding(0, s.metrics.setCardHeadPadEnd, 0, s.metrics.setCardHeadPadStart).FillWidth().AlignItems(ui.Center).Gap(s.metrics.setCardHeadGap).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Edge).Children(items)
}

// generated:end debugHead

// generated:begin debugClose by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugClose draws the close button of the debug card, the icon button of the head that closes the view: the declared icon icon at the
// named stroke act in the color muted, and label is its name and its tooltip. It presses the command command with params under the element
// name name.
func (s *Shell) debugClose(c *ui.Context, name, command, label, icon, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(s.metrics.actW, s.metrics.actH).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Muted
	// The hover draws the icon in the token fg and the background in inset.
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.actIcon
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end debugClose

// drawDebugProgress composes the progress of a save of the logs folder: the generated debugProgress row of the generated bar, named
// core.debug.progress, and the generated text of the written and the total megabytes.
func (s *Shell) drawDebugProgress(c *ui.Context, operation *DebugOperation) {
	share := float64(operation.Written) / float64(max(1, operation.Total))
	s.debugProgress(c, func() {
		s.debugProgressBar(s.binder.Name(c, "core.debug.progress", ""), &share)
		s.debugProgressText(c, megabytes(operation.Written)+" / "+megabytes(operation.Total)+" MB")
	})
}

// drawDebugFileRow draws a file of the list, the generated debugFileRow keyed and labelled by its path, with its name, its size and
// modification time, and its actions.
func (s *Shell) drawDebugFileRow(c *ui.Context, st DebugStyle, file DebugEntry, hasState bool) {
	s.debugFileRow(c, "core.debug.file", file.Path, file.Path, func() {
		s.debugPath(c, file.Path)
		s.debugNote(c, "", sizeText(file.Size)+" · "+TimeText(file.Modified, c.Locale()))
		params := map[string]any{"path": file.Path}
		s.debugFileActions(c, func() {
			if hasState {
				s.cardButton(c, "core.debug.state", "core.debug.state", "상태", file.Path, "", "", params, false, true, false)
			} else {
				debugFileSpace(c)
			}
			s.cardButton(c, "core.debug.view", "core.debug.view", "보기", file.Path, "", "", params, false, true, false)
			s.cardButton(c, "core.debug.save", "core.debug.save", "저장", file.Path, "", "", params, false, true, false)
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

// debugFileText draws the text of a shown file, its lines as the file holds them, each wrapped anywhere, selectable, showing its end while
// tail is set, showing text in the color fg. It is the element name.
func (s *Shell) debugFileText(c *ui.Context, name, text string, tail bool) ui.Element {
	line := ui.Text(s.binder.Name(c, name, ""), text).Wrap().MinWidth(0).Shrink(1).Selectable().SelectionColor(mixed(s.palette.Focus, s.palette.Bg, s.chromePercent("rename-selection-mix"))).Font(s.fontStack("mono-system")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg).Label(text)
	if tail {
		line.ScrollIntoView(ui.ScrollIntoViewOptions{Block: ui.ScrollEnd})
	}
	return line
}

// generated:end debugFileText
// generated:begin debugLine by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugLine draws one line of the timeline, of the tree of a state file or of a difference, wrapped anywhere and selectable: muted while it
// is only context, bold while its row is selected, showing text in the color fg. It is the element name.
func (s *Shell) debugLine(c *ui.Context, name, item, text string, context, selected bool) ui.Element {
	color, weight := s.palette.Fg, s.weight("weight-regular")
	if context {
		color = s.palette.Muted
	}
	if selected {
		weight = s.weight("weight-strong")
	}
	if context {
		color = s.palette.Muted
	}
	return ui.Text(s.binder.Name(c, name, item), text).Grow(1).Wrap().MinWidth(0).Shrink(1).Selectable().SelectionColor(mixed(s.palette.Focus, s.palette.Bg, s.chromePercent("rename-selection-mix"))).Font(s.fontStack("mono-system")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(weight).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color).Label(text)
}

// generated:end debugLine
// generated:begin debugProgressBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugProgressBar draws the bar of the progress of a save of the logs folder: the written share filled in the rail color on the line2
// track, filled by the share fraction of 0 to 1, or empty while fraction is nil, and returns it.
func (s *Shell) debugProgressBar(c *ui.Context, fraction *float64) ui.Element {
	height, radius := s.step("u-2"), s.step("u-1")
	bar := ui.Row(c).FillWidth().Grow(1).MinWidth(0).Height(height).Radius(radius).Background(s.palette.Line2).Role(ui.RoleProgress)
	share := float32(0)
	if fraction != nil {
		share = float32(min(max(*fraction, 0), 1))
		bar = bar.Range(0, 1, float64(share))
	}
	return bar.Children(func() {
		if share > 0 {
			ui.Box(c).Grow(share).Height(height).Radius(radius).Background(s.palette.Rail)
		}
		ui.Box(c).Grow(1 - share)
	})
}

// generated:end debugProgressBar
// generated:begin debugProgress by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugProgress draws the row of the progress of a save of the logs folder, its bar and its text, u-4 above the list: a row of no element
// name, and children draws its items.
func (s *Shell) debugProgress(c *ui.Context, children func()) {
	ui.Row(c).Padding(0, 0, s.step("u-4"), 0).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(children)
}

// generated:end debugProgress
// generated:begin debugProgressText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugProgressText draws the written and the total megabytes of a save of the logs folder, muted and small after its bar, showing text in
// the color muted. It is no element.
func (s *Shell) debugProgressText(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.fontToken("font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end debugProgressText
// generated:begin debugPane by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugPane draws the pane of the debug card under its head: the parts of the shown view in one column that takes the room of the card and
// scrolls them: a row of no element name, and children draws its items.
func (s *Shell) debugPane(c *ui.Context, head, children func(), position *ui.ScrollState) {
	ui.Scroll(c).TrackScroll(position).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Padding(float32(s.options.Declared.ChromeNumber("dbg-pane-pad-top", "px")), float32(s.options.Declared.ChromeNumber("dbg-pane-pad-x", "px")), float32(s.options.Declared.ChromeNumber("dbg-pane-pad-bottom", "px")), float32(s.options.Declared.ChromeNumber("dbg-pane-pad-x", "px"))).Children(func() {
		head()
		children()
	})
}

// generated:end debugPane

// generated:begin debugTimelineRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugTimelineRow draws a row of the timeline: the select mark button, the context button and the row text, aligned at their top so a long
// row text wraps beside the buttons: a row of no element name, and items draws its items.
func (s *Shell) debugTimelineRow(c *ui.Context, items func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Start).Gap(s.step("u-4")).Children(items)
}

// generated:end debugTimelineRow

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
		s.cardButton(c, "core.debug.timeline.select", "core.debug.timeline.select", mark, item, "", label, map[string]any{"row": index, "selected": !row.Selected}, false, false, true)
		s.cardButton(c, "core.debug.timeline.context", "core.debug.timeline.context", "주변", item, "", "행 주변 보기", map[string]any{"row": index}, false, false, true)
		s.debugLine(c, "core.debug.timeline.row", item, row.Line, row.Context, row.Selected)
	})
}

// generated:begin debugFilterRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugFilterRow draws the wrapping row of the controls of the timeline filter, whose items share its lines: a row of no element name, and
// items draws its items.
func (s *Shell) debugFilterRow(c *ui.Context, items ...func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Padding(0, 0, s.step("u-6"), 0).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(func() {
		basis := s.step("w-sort")
		for _, item := range items {
			ui.Box(c).Basis(basis).Grow(1).Shrink(1).MinWidth(0).Children(item)
		}
	})
}

// generated:end debugFilterRow

// generated:begin debugBody by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugBody draws the content of the debug view under its bar, which scrolls while the bar stays: a row of no element name, and children
// draws its items.
func (s *Shell) debugBody(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(children)
}

// generated:end debugBody

// generated:begin debugView by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block

// debugView draws the column of the parts of one view of the debug card: a row of no element name, and children draws its items.
func (s *Shell) debugView(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(children)
}

// generated:end debugView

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
	field := s.controlsTextInput(c, "core.debug.timeline."+name, &text, label, label, false, false, nil, false, 0, 0)
	if field.Changed() {
		timeline.Drafts[member] = text
		drafted = true
	}
	if drafted && (field.Submitted() || !field.Focused()) {
		delete(timeline.Drafts, member)
		run(map[string]any{member: text})
	}
}

// DebugStyle is the look of the pane of the card: the colors of the theme, the chrome metrics of workbench.json that the rules of the
// debug view of packages/workbench/app.css name. The layer, the card and its close button are the generated debugScrim, debugCard and
// debugClose.
type DebugStyle struct {
	Background, Rail, Fg, Muted        ui.Color
	ButtonRadius                       float32
	PanePadX, PaneTop, PaneBottom      float32
	RowGap, RowH, BarGap, CaptionGap   float32
	FieldPadY, Space1, Space2, Space3  float32
	LineHeight, TextControl, TextSmall float32
	Plain                              PlainControls
}
