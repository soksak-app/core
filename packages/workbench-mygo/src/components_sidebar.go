// The components of the sidebars of the mygo workbench (F1290-14). Each name is the name of the web component in
// packages/workbench/components-sidebar.js, and each component draws one visible object with the builder chain.

package workbench

import "github.com/egoist/mygo/ui"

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
