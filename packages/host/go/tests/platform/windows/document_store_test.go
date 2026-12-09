//go:build windows

package windows_test

import (
	"encoding/json"
	"errors"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	windowsplatform "github.com/soksak-app/core/packages/host/go/src/platform/windows"
	"github.com/soksak-app/core/packages/host/go/tests/platform/windows"
)

// The data store of the documents of a directory is the WebView2 environment of its regions: the end refuses a directory that is not
// absolute, a directory without a store, an open document of the directory and a call on the UI thread, and once the document closed
// it ends the store when the browser process of the environment ended, so the folder of the store is removed.
// contract: verification.native-test-facade.view-stores-end-before-removal
func TestTheEndOfADocumentStoreWaitsForItsBrowserProcess(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 300, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	folder, err := filepath.Abs("fixtures")
	if err != nil {
		t.Fatal(err)
	}
	address := (&url.URL{Scheme: "file", Path: "/" + filepath.ToSlash(filepath.Join(folder, "main-page.html"))}).String()
	directory := filepath.Join(t.TempDir(), "store")
	if err := windows.EndDocumentStore("relative"); err == nil || !strings.Contains(err.Error(), `"relative" is not absolute`) {
		t.Fatalf("the end of a relative directory answered %v, want the refusal of the directory", err)
	}
	if err := windows.EndDocumentStore(directory); err == nil || err.Error() != "no data store of the directory "+directory+" is open" {
		t.Fatalf("the end of a directory without a store answered %v, want the refusal of the missing store", err)
	}
	var host unsafe.Pointer
	onMainThread(func() { host, err = system.CreateSurface(window) })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { onMainThread(func() { system.CloseSurface(host) }) })
	// The state of the region comes on the main thread; the first state of a finished load ends the wait.
	loaded := make(chan struct{}, 1)
	var document unsafe.Pointer
	onMainThread(func() {
		document, err = system.CreateDocument(host, platform.DocumentOptions{Directory: directory, Folder: folder, Plugin: "probe",
			Label: "probe"}, func(state string) {
			var read struct {
				Loading bool   `json:"loading"`
				URL     string `json:"url"`
			}
			if json.Unmarshal([]byte(state), &read) == nil && !read.Loading && read.URL != "" {
				select {
				case loaded <- struct{}{}:
				default:
				}
			}
		})
		if err == nil && !system.LoadDocument(document, address) {
			err = errors.New("the region refused " + address)
		}
	})
	if err != nil {
		t.Fatal(err)
	}
	closeDocument := sync.OnceFunc(func() { onMainThread(func() { system.CloseDocument(document) }) })
	t.Cleanup(closeDocument)
	<-loaded
	if open, err := windows.DocumentStoreIsOpen(directory); err != nil || !open {
		t.Fatalf("the store of the open region is open: %t, %v", open, err)
	}
	if err := windows.EndDocumentStore(directory); err == nil || err.Error() != "a document of the directory is open" {
		t.Fatalf("the end of the store of an open region answered %v, want the refusal of the open document", err)
	}
	onMainThread(func() { err = windows.EndDocumentStore(directory) })
	if err == nil || !strings.Contains(err.Error(), "UI thread") {
		t.Fatalf("the end of a store on the UI thread answered %v, want the refusal of the UI thread", err)
	}
	closeDocument()
	if err := windows.EndDocumentStore(directory); err != nil {
		t.Fatalf("the store of the closed region did not end: %v", err)
	}
	if open, err := windows.DocumentStoreIsOpen(directory); err != nil || open {
		t.Fatalf("the ended store is open: %t, %v", open, err)
	}
	// The browser process of the store wrote its folder until it ended, so the folder is removed now.
	if err := os.RemoveAll(directory); err != nil {
		t.Fatalf("the folder of the ended store was not removed: %v", err)
	}
}

// A region whose surface closes before WebView2 gave its controller leaves the browser process that the creation of the environment
// started, and WebView2 answers that creation of the controller with E_ABORT, so no web view of the store names the process: the end of
// the store waits for the end of that process, so the folder of the store is removed.
// contract: verification.native-test-facade.view-stores-end-before-removal
func TestTheEndOfAStoreWaitsForTheBrowserOfARegionClosedBeforeItsController(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 300, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	folder, err := filepath.Abs("fixtures")
	if err != nil {
		t.Fatal(err)
	}
	directory := filepath.Join(t.TempDir(), "store")
	// The environment of the store answers on the main thread after the region asked it for its controller, which WebView2 gives in a
	// later turn of the message loop.
	created := make(chan struct{})
	var host, document unsafe.Pointer
	onMainThread(func() {
		if host, err = system.CreateSurface(window); err != nil {
			return
		}
		document, err = system.CreateDocument(host, platform.DocumentOptions{Directory: directory, Folder: folder, Plugin: "probe",
			Label: "probe"}, func(string) {})
		if err != nil {
			system.CloseSurface(host)
			return
		}
		windowsplatform.AfterDocumentEnvironmentCreated(directory, func() { close(created) })
	})
	if err != nil {
		t.Fatal(err)
	}
	<-created
	// The close of the surface destroys the host window of the region while its controller is being created.
	onMainThread(func() {
		system.CloseDocument(document)
		system.CloseSurface(host)
	})
	if err := windows.EndDocumentStore(directory); err != nil {
		t.Fatalf("the store of the region closed before its controller did not end: %v", err)
	}
	if err := os.RemoveAll(directory); err != nil {
		t.Fatalf("the folder of the ended store was not removed: %v", err)
	}
}
