package workbench_test

import (
	"math"
	"testing"
)

// TestTheHomeActionButtonsAreAsApartAsTheDeclaredGap checks that the action buttons of the home are home-acts-gap apart (settings-36
// 11.html, .ln-acts: gap 6px).
func TestTheHomeActionButtonsAreAsApartAsTheDeclaredGap(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	gap := declaredChrome(t)["home-acts-gap"]
	labels := []string{"새 프로젝트", "폴더 열기", "git 저장소 가져오기"}
	for i := 0; i+1 < len(labels); i++ {
		a, ok := homeButtonNode(f.tester.ElementTree(), labels[i])
		if !ok {
			t.Fatalf("the action button %s is not drawn", labels[i])
		}
		b, ok := homeButtonNode(f.tester.ElementTree(), labels[i+1])
		if !ok {
			t.Fatalf("the action button %s is not drawn", labels[i+1])
		}
		apart := b.Bounds.X - (a.Bounds.X + a.Bounds.W)
		if math.Abs(float64(apart-gap)) > 0.5 {
			t.Errorf("the action buttons %s and %s are %v apart, want %v", labels[i], labels[i+1], apart, gap)
		}
	}
}
