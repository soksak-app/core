package workbench_test

import (
	"math"
	"testing"
)

// TestTheHomeActionButtonsAreAsHighAsTheDeclaredHeight checks that each action button of the home is home-acts-h high (settings-36
// 11.html, .ln-acts: height 32px).
func TestTheHomeActionButtonsAreAsHighAsTheDeclaredHeight(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	height := declaredChrome(t)["home-acts-h"]
	for _, label := range []string{"새 프로젝트", "폴더 열기", "Git 저장소 가져오기"} {
		button, ok := homeButtonNode(f.tester.ElementTree(), label)
		if !ok {
			t.Fatalf("the action button %s is not drawn", label)
		}
		if math.Abs(float64(button.Bounds.H-height)) > 0.5 {
			t.Errorf("the action button %s is %v high, want %v", label, button.Bounds.H, height)
		}
	}
}
