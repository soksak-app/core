//go:build windows

package windows

// The WebView2 loader of the Go host library (docs/spec/native-surfaces.md#document-regions-on-windows). The Rust host links the
// static WebView2Loader of the WebView2 SDK; Go builds without cgo, so this file does what that loader does: it finds the installed
// Evergreen runtime of WebView2 in the registry, loads EmbeddedBrowserWebView.dll of that runtime and creates the environment through
// its export CreateWebViewEnvironmentWithOptionsInternal.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// webview2Client is the ClientState key of the stable channel of the Evergreen runtime of WebView2.
const webview2Client = `Software\Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`

// webview2FolderValue is the value of the ClientState key that holds the folder of the installed runtime version.
const webview2FolderValue = "EBWebView"

// webview2Access opens the keys for reading in the 32-bit view of the registry, where EdgeUpdate keeps them, as the loader does.
const webview2Access = registry.QUERY_VALUE | registry.WOW64_32KEY

// webview2RuntimeInstalled is the runtime type of an installed runtime, the type that the loader passes for the Evergreen runtime.
const webview2RuntimeInstalled = 0

// webview2MinimumVersion is the first runtime version that the loader accepts.
var webview2MinimumVersion = [4]uint64{86, 0, 616, 0}

// webview2Places are the registry keys of the runtime in the order in which the loader reads them: the install of the user, then the
// install of the machine.
var webview2Places = []struct {
	root registry.Key
	path string
}{
	{registry.CURRENT_USER, webview2Client},
	{registry.LOCAL_MACHINE, webview2Client},
}

// webview2Architecture is the folder of the runtime for the architecture of the process.
func webview2Architecture() (string, error) {
	switch runtime.GOARCH {
	case "amd64":
		return "x64", nil
	case "arm64":
		return "arm64", nil
	case "386":
		return "x86", nil
	}
	return "", fmt.Errorf("WebView2 runtime: no runtime for the architecture %s", runtime.GOARCH)
}

// webview2LibraryIn is the path of EmbeddedBrowserWebView.dll of architecture in folder, the folder of a runtime version whose last
// component is that version; a folder that names no version, or a version below webview2MinimumVersion, has none.
func webview2LibraryIn(folder, architecture string) (string, error) {
	parts := strings.Split(filepath.Base(folder), ".")
	if folder == "" || len(parts) != 4 {
		return "", fmt.Errorf("WebView2 runtime: folder %q names no version", folder)
	}
	var version [4]uint64
	for index, part := range parts {
		number, err := strconv.ParseUint(part, 10, 32)
		if err != nil {
			return "", fmt.Errorf("WebView2 runtime: folder %q names no version", folder)
		}
		version[index] = number
	}
	for index := range version {
		if version[index] < webview2MinimumVersion[index] {
			return "", fmt.Errorf("WebView2 runtime: version %s is below 86.0.616.0", filepath.Base(folder))
		}
		if version[index] > webview2MinimumVersion[index] {
			break
		}
	}
	return filepath.Join(folder, "EBWebView", architecture, "EmbeddedBrowserWebView.dll"), nil
}

// webview2Library returns the path of EmbeddedBrowserWebView.dll of the first installed runtime whose version folder holds it.
func webview2Library() (string, error) {
	architecture, err := webview2Architecture()
	if err != nil {
		return "", err
	}
	for _, place := range webview2Places {
		key, err := registry.OpenKey(place.root, place.path, webview2Access)
		if err != nil {
			continue
		}
		folder, _, folderErr := key.GetStringValue(webview2FolderValue)
		key.Close()
		if folderErr != nil {
			continue
		}
		library, err := webview2LibraryIn(folder, architecture)
		if err != nil {
			continue
		}
		if _, err := os.Stat(library); err == nil {
			return library, nil
		}
	}
	return "", errors.New("WebView2 runtime: no installed runtime")
}

// createEnvironment is the export CreateWebViewEnvironmentWithOptionsInternal of the runtime, found once.
var createEnvironment = sync.OnceValues(func() (*sys.Proc, error) {
	library, err := webview2Library()
	if err != nil {
		return nil, err
	}
	dll, err := sys.LoadDLL(library)
	if err != nil {
		return nil, fmt.Errorf("WebView2 runtime %s: %w", library, err)
	}
	proc, err := dll.FindProc("CreateWebViewEnvironmentWithOptionsInternal")
	if err != nil {
		return nil, fmt.Errorf("WebView2 runtime %s: %w", library, err)
	}
	return proc, nil
})

// newEnvironment asks the runtime for an environment whose user data folder is folder, with the options of the regions that register
// the soksak scheme (document_scheme.go); completed receives the HRESULT and the ICoreWebView2Environment, which COM lends for the call,
// in a later turn of the UI thread.
func newEnvironment(folder string, completed func(result, environment uintptr)) error {
	proc, err := createEnvironment()
	if err != nil {
		return err
	}
	name, err := sys.UTF16PtrFromString(folder)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, completed)
	// default: the export reports its failure in the HRESULT that it returns.
	result, _, _ := proc.Call(1 /* true, as the loader passes */, webview2RuntimeInstalled, uintptr(unsafe.Pointer(name)), schemeOptions(), handler)
	comCall(handler, slotRelease)
	if failedResult(result) {
		return resultError("CreateWebViewEnvironmentWithOptionsInternal", result)
	}
	return nil
}
