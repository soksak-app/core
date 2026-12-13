// The work area component of the mygo workbench (F1290-11): the plane of the shown project beside the column of the project tabs,
// and above the row of the project tabs. chrome.go calls it, and it draws its object with the builder chain of the function it replaced.
package workbench

import (
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// drawWorkArea draws the spaces and the plane of the shown project beside the column of the project tabs at the left or the right, and above
// the row of the project tabs at the bottom. The column runs from under the first row to the status bar; the row runs across the window.
func (s *Shell) drawWorkArea(c *ui.Context, width, height float32) {
	left, right, bottom := s.projectColumnWidth(), s.rightColumnWidth(), s.bottomRowHeight()
	workHeight := height - bottom
	if left == 0 && right == 0 && bottom == 0 {
		s.drawWork(c, width, height)
	} else {
		ui.Column(c).Size(width, height).Children(func() {
			ui.Row(c).Size(width, workHeight).Children(func() {
				if left > 0 {
					s.drawProjectColumn(c, left, "left")
				}
				ui.Column(c).Size(width-left-right, workHeight).Children(func() { s.drawWork(c, width-left-right, workHeight) })
				if right > 0 {
					s.drawProjectColumn(c, right, "right")
				}
			})
			if bottom > 0 {
				s.drawProjectRow(c)
			}
		})
	}
	// The stage stands below the title bar and the space row, beside the project column. Its edges are drawn over it.
	stageTop := s.chromeHeight() + s.spaceRowHeight()
	stage := layout.Rect{X: float64(left), Y: float64(stageTop), W: float64(width - left - right), H: float64(workHeight - s.spaceRowHeight())}
	// The edges of the hidden sides with a choice stand in the stage and show while the pointer is in its content area (design: .area:hover
	// .edge). The area is measured before the edges are drawn, with PassThrough, so it takes no press from the content under it, as the
	// hand code did; the edges stand in a host over the stage that passes presses through.
	area := ui.Column(c).Absolute().Left(float32(stage.X)).Top(float32(stage.Y)).Size(float32(stage.W), float32(stage.H)).PassThrough()
	_, _, inArea := area.PointerPosition()
	host := ui.Column(c).Absolute().Left(float32(stage.X)).Top(float32(stage.Y)).Size(float32(stage.W), float32(stage.H)).PassThrough()
	choices := s.sidebars.Sides()
	if inArea {
		host.Children(func() {
			for _, side := range layout.WindowSides {
				// silent: the settings store checks the type of the value of a side.
				if on, _ := s.settings.Value(side).(bool); on || !slices.Contains(choices, side) {
					continue
				}
				s.sidebarEdge(c, func() {
					s.sidebarEdgeButton(c, "core.sidebar.edge", "core.settings.change", sideNames[side], "plus", side, settingChange{Key: side, Value: true, Scope: s.settings.Source(side)}, side)
				}, side, inArea)
			}
		})
	}
}

// drawSettingsTabPlace takes the content rectangle while the settings tab is in front, which draws over it, so the status bar keeps its
// place at the bottom edge (docs/spec/external-sidebars.md#status-bar).
func (s *Shell) drawSettingsTabPlace(c *ui.Context, width, height float32) {
	ui.Box(c).Size(width, height)
}

// generated:begin workEmptyState by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// workEmptyState draws the empty state over the body of an empty card: a muted line above the add-tab button, the line wrapping out of view
// when the body is too low: a row of no element name, and children draws its items. It returns the row, which its caller places.
func (s *Shell) workEmptyState(c *ui.Context, children func()) ui.Element {
	return ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Reverse().Wrap().AlignContent(ui.Start).Justify(ui.Center).Gap(s.metrics.placeholderGap).TextColor(s.palette.Muted).Clip().Children(children)
}

// generated:end workEmptyState

// generated:begin workEmptyAction by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// workEmptyAction draws the row across the body of an empty card that centers its add-tab button and keeps its height, so the button stays
// in the body when the line wraps out of it: a row of no element name, and children draws its items.
func (s *Shell) workEmptyAction(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).FillWidth().AlignItems(ui.Stretch).Justify(ui.Center).Children(children)
}

// generated:end workEmptyAction

// generated:begin workEmptyLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// workEmptyLine draws the line of the empty state of an empty card: a paragraph across the body that keeps its height, centered, u-6 in
// from both sides, at the size setting in the muted color, its line line-height, with the margin of one line under it, showing text in the
// color muted. It is no element.
func (s *Shell) workEmptyLine(c *ui.Context, text string) {
	ui.Text(c, text).Padding(0, s.step("u-6"), 0, s.step("u-6")).Margin(0, 0, s.textBody(), 0).FillWidth().Shrink(0).TextAlign(ui.Center).Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end workEmptyLine

// drawEmptyState draws the empty state in the body of the empty card id (docs/spec/example-model.md#empty-card): the line above the button
// that adds a tab, in the look of the placeholder. The column stacks its children from the bottom and wraps, and the button comes first, so the line
// stands above the button while both fit and a body too low for both wraps the line into a second column outside the body, which clips it,
// and keeps the button, as emptyCardFrame of packages/workbench/components-card.js lays it out. The line wraps inside the width of the
// body; the label of the button stays on one line.
func (s *Shell) drawEmptyState(c *ui.Context, id string) {
	state := EmptyCardBody(s.options.Declared.CardTools, 0, s.fullscreen == id)
	s.workEmptyState(c, func() {
		ui.Row(c).FillWidth().Shrink(0).Justify(ui.Center).Children(func() {
			// default: an enabled button has no tooltip (title empty), because its label names the action.
			title := ""
			if !state.Enabled {
				title = state.Title
			}
			button := s.cardButton(c, "core.card.empty-add", "core.card.empty-add", state.Action, id, title, "", cardParam{Card: id}, !state.Enabled, false, false).Shrink(0)
			s.anchored("core.card.empty-add/"+id, button)
		})
		s.workEmptyLine(c, state.Line)
	}).Fill()
}

// generated:begin workPlaceholder by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// workPlaceholder draws the placeholder of a tab whose plugin is not loaded: its reason line and, under it, the install or enable button
// when there is one, stacked and centered in the slot the caller places: a row of no element name, and children draws its items. It returns
// the row, which its caller places.
func (s *Shell) workPlaceholder(c *ui.Context, children func()) ui.Element {
	return ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Justify(ui.Center).Gap(s.metrics.placeholderGap).TextColor(s.palette.Muted).Children(children)
}

// generated:end workPlaceholder

// generated:begin workPlaceholderLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// workPlaceholderLine draws the reason line of the placeholder of a tab whose plugin is not loaded: a paragraph at the size setting in the
// muted color, its line line-height, with the margin of one line under it, showing text in the color muted. It is no element.
func (s *Shell) workPlaceholderLine(c *ui.Context, text string) {
	ui.Text(c, text).Margin(0, 0, s.textBody(), 0).Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end workPlaceholderLine

// drawPlaceholder draws the placeholder of a tab whose plugin is not loaded: the line of its reason, and under it the action button
// when there is one (button is nil without an action). The line is a paragraph with the margin of one line under it, as the page has.
func (s *Shell) drawPlaceholder(c *ui.Context, line string, button func()) {
	s.workPlaceholder(c, func() {
		s.workPlaceholderLine(c, line)
		if button != nil {
			button()
		}
	}).Fill()
}
