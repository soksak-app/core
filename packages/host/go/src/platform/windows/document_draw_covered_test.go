//go:build windows && diagnostics

package windows

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A diagnostic build turns off the native window occlusion of Chromium in the environments of the regions.
// contract: platform.windows.document.covered-drawing-turns-off-the-occlusion
func TestTheRegionEnvironmentsTurnOffTheOcclusionInADiagnosticBuild(t *testing.T) {
	options := schemeOptions()
	if arguments, read := comText(options, optionsGetAdditionalBrowserArguments); !read ||
		arguments != "--disable-features=CalculateNativeWinOcclusion" {
		t.Fatalf("the browser arguments %q %v", arguments, read)
	}
}

// The covered drawing answers a window in both states and refuses a handle that names no window.
// contract: platform.windows.document.covered-drawing-turns-off-the-occlusion
func TestTheCoveredDrawingAnswersAWindowAndRefusesNoWindow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	for _, draw := range []bool{true, false} {
		if err := (implementation{}).DrawDocumentsCovered(platform.Window(window), draw); err != nil {
			t.Fatal(err)
		}
	}
	destroyTestWindow(t, window)
	if err := (implementation{}).DrawDocumentsCovered(platform.Window(window), true); err == nil ||
		err.Error() != "the covered drawing names no window" {
		t.Fatalf("a handle that names no window: %v", err)
	}
}
