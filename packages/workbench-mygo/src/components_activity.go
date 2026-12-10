package workbench

import (
	"github.com/egoist/mygo/ui"
)

// generated:begin activityIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// activityIcon draws the activity glyph before the name of a tab, a group header, a space tab or a project tab: attention, failed, running
// or idle, with the activity name as label and tooltip: the image name of item, named and tipped by label, the icon of activity of the
// table of the spec at the share activity-icon-em of text, and returns it.
func (s *Shell) activityIcon(c *ui.Context, name, item, activity, label string, text float32) ui.Element {
	activity = s.choiceOr("activityIcon", "activity", activity, "idle", "attention", "failed", "running", "idle")
	icon := "activity-attention"
	switch activity {
	case "failed":
		icon = "activity-failed"
	case "running":
		icon = "activity-running"
	case "idle":
		icon = "activity-idle"
	}
	color := s.palette.Muted
	if activity == "attention" {
		color = s.palette.Focus
	}
	if activity == "failed" {
		color = s.palette.Fail
	}
	if activity == "running" {
		color = s.palette.Rail
	}
	size := text * float32(s.options.Declared.ChromeNumber("activity-icon-em", "em"))
	return ui.Icon(s.binder.Name(c, name, item), s.declaredIcon(icon, "activity")).
		Size(size, size).Shrink(0).TextColor(color).Role(ui.RoleImage).Label(label).Tooltip(label)
}

// generated:end activityIcon
