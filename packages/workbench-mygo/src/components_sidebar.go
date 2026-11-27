// The components of the sidebars of the mygo workbench (F1290-14). Each name is the name of the web component in
// packages/workbench/components-sidebar.js, and each component draws one visible object with the builder chain.

package workbench

import (
	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// missingLine draws the warning line of a missing plugin at the top of its sidebar, with the action of its state. Each line has the
// height of the status line (docs/spec/plugins.md#missing-plugins).
func missingLine(c *ui.Context, binder *Binder, frame SidebarFrame, line MissingLine, metrics SidebarMetrics) {
	theme := c.Theme()
	label := line.Note
	ui.Row(binder.Name(c, "core.sidebar.missing", frame.Sidebar+":"+line.Plugin)).FillWidth().Height(metrics.FootH).AlignItems(ui.Center).
		Gap(metrics.StatusGap).PaddingX(metrics.StatusPad).Role(ui.RoleStatus).Label(label).Children(func() {
		ui.Text(c, "⚠").SingleLine().FontSize(metrics.StatusText).TextColor(metrics.Warn)
		ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Grow(1).FontSize(metrics.StatusText).TextColor(metrics.Warn)
		if line.Action != nil && binder.Declares(line.Action.Command) {
			action := line.Action
			binder.Press(c, "core.sidebar.missing", action.Command, frame.Sidebar+":"+line.Plugin, action.Params).Role(ui.RoleButton).Children(func() {
				ui.Text(c, action.Label).NoWrap().FontSize(metrics.StatusText).TextColor(theme.Text)
			})
		}
	})
}

// sidebarNoticeLine draws the notice of a sidebar in its status line: the title and the text, the first action and the close control, as
// the card notice line draws them (docs/spec/notifications.md#sidebar-notice).
func sidebarNoticeLine(c *ui.Context, binder *Binder, notice *errorToast, metrics SidebarMetrics) {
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

// cardSurface draws the surface of the card id in its rectangle: it clips its content and takes the input of the card.
func (s *Shell) cardSurface(c *ui.Context, id string, rect layout.Rect, inset float32, children func()) {
	ui.Box(s.binder.Name(c, "core.card", id)).Role(ui.RoleGroup).Label(id).Absolute().Left(float32(rect.X)+inset).Top(float32(rect.Y)+inset).
		Size(float32(rect.W), float32(rect.H)).Background(s.palette.Card).Border(s.palette.CardBorder(), s.palette.Edge).Radius(s.palette.CardRadius()).
		ObserveInput(s.placeInput(CardScope(id))).Clip().Column().Children(children)
}

// sidebarContent draws the box in which the frame of a sidebar is drawn.
func sidebarContent(c *ui.Context, box layout.Rect, children func()) {
	ui.Box(c).Size(float32(box.W), float32(box.H)).Children(children)
}

// sideSurface draws the surface of a side of a card in its place, with the card background.
func (s *Shell) sideSurface(c *ui.Context, place layout.Rect, children func()) {
	ui.Box(c).Absolute().Left(float32(place.X)).Top(float32(place.Y)).Size(float32(place.W), float32(place.H)).Background(s.palette.Card).Children(children)
}

// gripBox draws the grip of a side: the splitter that sizes the side and folds it, with the edge of the side and its cursor.
func (s *Shell) gripBox(c *ui.Context, title string, cursor ui.Cursor, left, top, w, h float32, edges [4]float32, input func(ui.InputEvent) bool) ui.Element {
	return ui.Box(c).Role(ui.RoleSplitter).Label(title).Tooltip(title).Absolute().Left(left).Top(top).Size(w, h).Cursor(cursor).
		BorderWidth(edges[0], edges[1], edges[2], edges[3]).BorderColor(s.palette.Edge).HandleInput(input)
}

// sideToggleIcon draws the panel icon of a side in the header control of the side, in color.
func (s *Shell) sideToggleIcon(c *ui.Context, side layout.Side, color ui.Color) {
	ui.Icon(c, s.panelIcon(side)).Size(s.metrics.cardIcon, s.metrics.cardIcon).TextColor(color)
}

// sidebarEdge draws the edge of a hidden side in its rectangle, which holds the button that opens the side.
func (s *Shell) sidebarEdge(c *ui.Context, edge layout.Rect) ui.Element {
	return ui.Column(c).Absolute().Left(float32(edge.X)).Top(float32(edge.Y)).Size(float32(edge.W), float32(edge.H)).Center()
}

// sidebarEdgeButton draws the label of the button of a hidden side's edge.
func (s *Shell) sidebarEdgeButton(c *ui.Context, label string) {
	ui.Text(c, label).SingleLine().FontSize(s.frameFont(s.textCaption())).TextColor(s.palette.Fg)
}
