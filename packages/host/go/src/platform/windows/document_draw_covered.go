//go:build windows && diagnostics

package windows

// The covered drawing of the document regions of a window on Windows (docs/spec/native-surfaces.md#document-regions-on-windows).
// WebView2 has no occlusion setting of a controller: the hiding of the document of a covered window is the native window occlusion of
// Chromium, a feature of the browser process that only the browser arguments of an environment set, for every web view of its user
// data folder. A diagnostic build therefore creates the environment of every region with that feature off, so the document of a
// region of a covered window stays visible as on Linux, and the covered drawing of a window checks only its window.

import (
	"errors"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

func init() {
	documentBrowserArguments = "--disable-features=CalculateNativeWinOcclusion"
}

// DrawDocumentsCovered makes the document regions of the window draw while the window is covered, or ends that: the environments of
// the regions already turn off the occlusion for every region, so it answers a window and refuses a handle that names no window.
func (implementation) DrawDocumentsCovered(window platform.Window, _ bool) error {
	// default: IsWindow answers only the flag, refused below when false.
	if valid, _, _ := procIsWindow.Call(uintptr(window)); valid == 0 {
		return errors.New("the covered drawing names no window")
	}
	return nil
}
