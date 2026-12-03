// An inactive bar tab has no fill: its inside is the colour of the bar above it (docs/design/settings-projects-plugins.html, .ptab).
package workbench_test

import "testing"

func TestAnInactiveBarTabHasNoFill(t *testing.T) {
	f, first, _ := twoProjects(t)
	box := f.box("core.project-tab", first) // the second project is opened and selected, so the first is inactive
	inside := f.pixelOf(box.X+4, box.Y+box.H/2)
	above := f.pixelOf(box.X+4, box.Y-2)
	if inside != above {
		t.Fatalf("the inside of the inactive project tab is %v, want the bar colour %v above it", inside, above)
	}
}
