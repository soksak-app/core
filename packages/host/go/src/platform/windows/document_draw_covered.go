//go:build windows && diagnostics

package windows

// The covered drawing of the document regions on Windows (docs/spec/native-surfaces.md#document-regions-on-windows). WebView2 switches
// the native occlusion detection of Chromium off only through a browser argument of an environment at its creation, so a diagnostic
// build creates the shared environment of each data store directory with it, and every region of the build draws while its window is
// covered.

import (
	"fmt"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

func init() {
	regionBrowserArguments = "--disable-features=CalculateNativeWinOcclusion"
}

// DrawDocumentsCovered answers for a window that exists and changes no region, because every region of a diagnostic build draws while
// its window is covered.
func (implementation) DrawDocumentsCovered(window platform.Window, _ bool) error {
	// default: IsWindow sets no error that GetLastError reads, so its value is the whole answer.
	if exists, _, _ := procIsWindow.Call(uintptr(window)); exists == 0 {
		return fmt.Errorf("the covered drawing names no window: %#x", uintptr(window))
	}
	return nil
}
