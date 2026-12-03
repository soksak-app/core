package workbench_test

import "testing"

// The labels of the key line of the project home are 11 points, the design's .ln-foot (docs/design/settings-projects-plugins.html, set-text-xs).
func TestTheHomeKeyLabelsHaveTheDesignSize(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	for _, label := range []string{"이동", "열기", "설정 · 플러그인"} {
		sizes := textSizesOf(f.tester.ElementTree(), label)
		if len(sizes) == 0 || sizes[len(sizes)-1] != 11 {
			t.Fatalf("the key label %s is drawn at %v points, want set-text-xs, 11", label, sizes)
		}
	}
}
