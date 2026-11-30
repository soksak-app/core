package workbench_test

import (
	"fmt"
	"math"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The card of the debug view is at most set-card-max-h of the window high, as the max-height of .set-card in the viewport of the web
// page, which is the whole window; a list longer than the card scrolls inside it (docs/spec/debug.md#files).
func TestTheDebugCardIsAtMostTheDeclaredShareOfTheWindowHigh(t *testing.T) {
	f, stored := surfaceShell(t)
	stored.debug.files = map[string]string{}
	for index := range 80 {
		stored.debug.files[fmt.Sprintf("logs/app-%02d.log", index)] = "line"
	}
	f.do("core.debug.open", nil)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := declared.ChromeValue("set-card-max-h")
	if !strings.HasSuffix(share, "vh") {
		t.Fatalf("set-card-max-h is %q, not a share of the viewport", share)
	}
	percent := declared.ChromeNumber("set-card-max-h", "vh")
	// The scrim of the view covers the whole window.
	window := exposedNodeOf(f, "core.debug.scrim", "").Bounds
	card := exposedNodeOf(f, "core.debug.card", "").Bounds
	if want := window.H * float32(percent) / 100; math.Abs(float64(card.H-want)) > 0.5 {
		t.Fatalf("the debug card of 80 files is %v high in a window %v high, not set-card-max-h %v", card.H, window.H, want)
	}
}
