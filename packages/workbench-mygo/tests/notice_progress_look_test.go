package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The bar of a progress entry is the Progress of the page (.set-progress of packages/workbench/settings.css): the track in bg4 and the
// done part in the accent rail, the bar of the design, so the three workbenches draw one bar.
func TestTheBarOfAProgressEntryDrawsTheProgressOfThePage(t *testing.T) {
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	track, done := workbench.NoticeProgressLook(palette)
	if track != palette.Bg4 {
		t.Errorf("the track of the bar is %v, the page draws bg4 %v", track, palette.Bg4)
	}
	if done != palette.Rail {
		t.Errorf("the done part of the bar is %v, the page draws rail %v", done, palette.Rail)
	}
}
