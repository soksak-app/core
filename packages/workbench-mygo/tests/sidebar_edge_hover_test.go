package workbench_test

import "testing"

// TheEdgeButtonStaysWhileThePointerIsInTheStageIncludingOverIt: the edge button of a hidden side shows while the pointer is in the content
// area of the stage, and it stays when the pointer moves onto the button itself, as the design's .area:hover .edge shows it
// (docs/design/settings-projects-plugins.html, line 78). It goes when the pointer leaves the area.
func TestTheEdgeButtonStaysWhileThePointerIsInTheStageIncludingOverIt(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"right": false}, "scope": "common"})
	window := f.tester.ElementTree()[0].Bounds

	f.tester.Move(window.W/2, 400)
	f.settle()
	if !f.has("core.sidebar.edge", "right") {
		t.Fatal("the edge button of the right side does not show while the pointer is in the content area")
	}
	edge := element(t, f.tester, "core.sidebar.edge", "right")

	// The pointer is over the button: the area still holds the pointer, so the button stays.
	f.tester.Move(edge.Bounds.X+edge.Bounds.W/2, edge.Bounds.Y+edge.Bounds.H/2)
	f.settle()
	if !f.has("core.sidebar.edge", "right") {
		t.Fatal("the edge button goes while the pointer is over it, inside the content area")
	}

	// Back in the area, off the button: still shown.
	f.tester.Move(window.W/2, 400)
	f.settle()
	if !f.has("core.sidebar.edge", "right") {
		t.Fatal("the edge button goes while the pointer is in the content area")
	}

	// Above the stage, in the title bar: the button goes.
	f.tester.Move(window.W/2, 4)
	f.settle()
	if f.has("core.sidebar.edge", "right") {
		t.Fatal("the edge button shows while the pointer is outside the content area")
	}
}
