//go:build windows

package windows

import (
	"path/filepath"
	"testing"

	"golang.org/x/sys/windows/registry"
)

// The loader of the WebView2 SDK reads the stable channel from the ClientState key of the user and then of the machine, in the 32-bit
// view of the registry, and takes the folder of the runtime version from its value EBWebView.
func TestTheWebView2RuntimeIsReadFromTheClientStateOfTheUserThenOfTheMachine(t *testing.T) {
	const state = `Software\Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`
	if len(webview2Places) != 2 || webview2Places[0].root != registry.CURRENT_USER || webview2Places[1].root != registry.LOCAL_MACHINE {
		t.Fatalf("the places are the user and then the machine, got %+v", webview2Places)
	}
	for _, place := range webview2Places {
		if place.path != state {
			t.Fatalf("a place is the ClientState key of the stable channel, got %s", place.path)
		}
	}
	if webview2Access != registry.QUERY_VALUE|registry.WOW64_32KEY {
		t.Fatalf("the keys are read in the 32-bit view, got %#x", webview2Access)
	}
	if webview2FolderValue != "EBWebView" {
		t.Fatalf("the folder of the runtime is the value EBWebView, got %s", webview2FolderValue)
	}
}

// The library of a runtime lies under the folder of its version, and a version below 86.0.616.0, the first that the loader accepts, or
// a folder that names no version has no library.
func TestTheWebView2LibraryLiesUnderTheFolderOfACompatibleVersion(t *testing.T) {
	folder := filepath.Join(`C:\Program Files (x86)\Microsoft\EdgeWebView\Application`, "120.0.2210.91")
	library, err := webview2LibraryIn(folder, "arm64")
	if err != nil || library != filepath.Join(folder, "EBWebView", "arm64", "EmbeddedBrowserWebView.dll") {
		t.Fatalf("the library of 120.0.2210.91, got %q, %v", library, err)
	}
	if _, err := webview2LibraryIn(filepath.Join(`C:\Edge`, "86.0.616.0"), "x64"); err != nil {
		t.Fatalf("86.0.616.0 is accepted, got %v", err)
	}
	for _, refused := range []string{filepath.Join(`C:\Edge`, "86.0.615.9"), filepath.Join(`C:\Edge`, "85.9.9999.0"), `C:\Edge\Application`, `C:\Edge\1.2.3`, ""} {
		if library, err := webview2LibraryIn(refused, "x64"); err == nil {
			t.Fatalf("%q has no library, got %q", refused, library)
		}
	}
}
