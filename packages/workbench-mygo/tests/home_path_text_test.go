package workbench_test

import "testing"

// The path of each project row is drawn at 11 points, the design's .ln-path (docs/design/settings-projects-plugins.html, 11px mono), and the element tree holds
// it, so the size of each path is measured there.
func TestTheHomeRowPathIsDrawnAtTheDesignSize(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	for _, root := range []string{"/work/alpha", "/work/beta"} {
		sizes := textSizesOf(f.tester.ElementTree(), root)
		if len(sizes) == 0 || sizes[len(sizes)-1] != 11 {
			t.Fatalf("the path %s is drawn at %v points, want 11", root, sizes)
		}
	}
}
