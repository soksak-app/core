// The status bar pads its ends by 10 points and spaces its items by 14 points, as the design status bar does (docs/design/settings-projects-plugins.html, .sbar).
package workbench_test

import "testing"

func TestTheStatusBarSpacesItsItemsAsTheDesign(t *testing.T) {
	f := projectWithPlugins(t)
	// The status bar spans the window from its left edge, so the first item starts at the padding.
	home := f.box("core.statusbar.home", "")
	project := f.box("core.statusbar.project", "")
	if got := home.X; got != 10 {
		t.Fatalf("the first item starts %v points into the status bar, want the design padding 10", got)
	}
	if got := project.X - (home.X + home.W); got != 14 {
		t.Fatalf("the items are %v points apart, want the design gap 14", got)
	}
}
