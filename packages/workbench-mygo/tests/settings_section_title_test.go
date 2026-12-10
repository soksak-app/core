package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The title of a section of a settings page is the heading core.settings-tab.section-title, controlsSectionTitle of
// docs/spec/components/controls.json, at set-text-sm (12) and set-grp-t-weight (650), one for each titled section in the order of the page
// (docs/spec/settings.md#controls).
func TestTheTitleOfASectionIsTheHeadingCoreSettingsTabSectionTitle(t *testing.T) {
	titles := exposedNodesOf(settingsMetricsPage(t, "look").tester.ElementTree(), "core.settings-tab.section-title")
	if len(titles) == 0 {
		t.Fatal("the page 모양 holds no element core.settings-tab.section-title")
	}
	if titles[0].Text != "테마" {
		t.Errorf("the first section title is %q, want 테마", titles[0].Text)
	}
	for _, title := range titles {
		if title.Role != ui.RoleHeading || title.FontSize != 12 || title.FontWeight != 650 {
			t.Errorf("the section title %q is %v at %v points and weight %d, want a heading at 12 points and weight 650", title.Text, title.Role, title.FontSize, title.FontWeight)
		}
	}
}
