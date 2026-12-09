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
	"sync"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// webview2Client is the EdgeUpdate client key of the Evergreen runtime of WebView2.
const webview2Client = `Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`

// webview2RuntimeInstalled is the runtime type of an installed runtime, the type that the loader passes for the Evergreen runtime.
const webview2RuntimeInstalled = 0

// webview2Places are the registry keys of the runtime in the order in which the loader reads them: a machine-wide install of a 64-bit
// system, a machine-wide install, and an install of the user.
var webview2Places = []struct {
	root registry.Key
	path string
}{
	{registry.LOCAL_MACHINE, `SOFTWARE\WOW6432Node\` + webview2Client},
	{registry.LOCAL_MACHINE, `SOFTWARE\` + webview2Client},
	{registry.CURRENT_USER, `SOFTWARE\` + webview2Client},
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

// webview2Library returns the path of EmbeddedBrowserWebView.dll of the first installed runtime whose version folder holds it.
func webview2Library() (string, error) {
	architecture, err := webview2Architecture()
	if err != nil {
		return "", err
	}
	for _, place := range webview2Places {
		key, err := registry.OpenKey(place.root, place.path, registry.QUERY_VALUE)
		if err != nil {
			continue
		}
		version, _, versionErr := key.GetStringValue("pv")
		location, _, locationErr := key.GetStringValue("location")
		key.Close()
		if versionErr != nil || locationErr != nil || version == "" || version == "0.0.0.0" {
			continue
		}
		library := filepath.Join(location, version, "EBWebView", architecture, "EmbeddedBrowserWebView.dll")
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

// newEnvironment asks the runtime for an environment whose user data folder is folder; completed receives the HRESULT and the
// ICoreWebView2Environment, which COM lends for the call, in a later turn of the UI thread.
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
	result, _, _ := proc.Call(1, webview2RuntimeInstalled, uintptr(unsafe.Pointer(name)), 0, handler)
	comCall(handler, slotRelease)
	if failedResult(result) {
		return resultError("CreateWebViewEnvironmentWithOptionsInternal", result)
	}
	return nil
}
