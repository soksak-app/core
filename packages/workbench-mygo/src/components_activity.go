package workbench

import (
	"fmt"

	"github.com/egoist/mygo/ui"
)

// drawActivityIcon draws the icon of an activity, size wide, with the declared name of the activity as its label and tooltip, as
// drawActivity of packages/workbench/activity.js.
func (s *Shell) drawActivityIcon(c *ui.Context, name, item, activity string, size float32, label string) ui.Element {
	paint := fmt.Sprintf(`fill="none" stroke="currentColor" stroke-width="%g"`, s.metrics.activityStroke)
	return ui.Icon(s.binder.Name(c, name, item), s.declaredIcon("0 0 16 16", paint, s.options.Declared.Icons["activity-"+activity].SVG)).
		Size(size, size).Shrink(0).TextColor(s.activityColor(activity)).Role(ui.RoleImage).Label(label).Tooltip(label)
}

// activityColor is the color of the icon of activity; none is the error color, which belongs to the display of errors.
func (s *Shell) activityColor(activity string) ui.Color {
	switch activity {
	case "attention":
		return s.palette.Focus
	case "failed":
		return s.palette.Fail
	case "running":
		return s.palette.Rail
	}
	return s.palette.Muted
}
