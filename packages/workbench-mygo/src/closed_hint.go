package workbench

import "github.com/egoist/mygo/ui"

// drawClosedSettingsHint draws the hint at the bottom right of the work screen after the settings tab of this window was closed: the text
// The hint shows the closed settings tab and the open-settings button, which runs core.settings.open (docs/spec/settings.md#opening-and-closing). It shows only while
// the work screen is in front and only after this window opened the tab, and it hides when the tab opens again.
func (s *Shell) drawClosedSettingsHint(c *ui.Context) {
	if s.settingsState.open || !s.settingsState.openedOnce || s.browsing || s.opened() == nil {
		return
	}
	s.drawClosedHint(c)
}
