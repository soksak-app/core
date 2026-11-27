package workbench

import (
	"strings"
	"testing"
)

// TestABadgeToneErrIsRefused checks that a badge tone outside ok, warn, acc and neutral stops the drawing: err is not a tone
// (docs/spec/settings.md#controls), so a badge of that tone is a caller defect and not a color.
func TestABadgeToneErrIsRefused(t *testing.T) {
	var recovered any
	func() {
		defer func() { recovered = recover() }()
		_ = (&Shell{}).badgeColor("err")
	}()
	message, _ := recovered.(string)
	if !strings.Contains(message, `badge tone "err" is not one of ok, warn, acc, neutral`) {
		t.Fatalf("badgeColor(\"err\") did not refuse with the tone list, recovered %v", recovered)
	}
}
