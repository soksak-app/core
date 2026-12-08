//go:build windows && diagnostics

package windows

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.document-region.diagnostic-covered-drawing
func TestADiagnosticBuildDrawsEveryRegionWhileItsWindowIsCovered(t *testing.T) {
	covered, ok := any(implementation{}).(interface {
		DrawDocumentsCovered(window platform.Window, draw bool) error
	})
	if !ok {
		t.Fatal("the platform has no covered drawing of the document regions")
	}
	window := platform.Window(testWindow(t))
	for _, draw := range []bool{true, false} {
		if err := covered.DrawDocumentsCovered(window, draw); err != nil {
			t.Errorf("the covered drawing %v: %v", draw, err)
		}
	}
	if regionBrowserArguments != "--disable-features=CalculateNativeWinOcclusion" {
		t.Errorf("the environments of the regions take the browser arguments %q", regionBrowserArguments)
	}
}
