//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"math"
	"path/filepath"
	"strings"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// contract: platform.windows.core-root.stored-once
func TestTheCoreRootResolverIsStoredOnceAndTheImportMapIsKept(t *testing.T) {
	resolve := func(string, string) ([]byte, string, bool) { return nil, "", false }
	if err := (implementation{}).SetCoreRoot(resolve); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetCoreRoot(resolve); err == nil || err.Error() != "the core root resolver is already set" {
		t.Fatalf("second resolver: %v", err)
	}
	for _, text := range []string{`{"imports":{}}`, `{"imports":{"soksak":"soksak://core/soksak.js"}}`} {
		if err := (implementation{}).SetViewImportMap(text); err != nil {
			t.Fatal(err)
		}
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if _, _, found := coreRoot.resolve("plugin", "/a.js"); found {
		t.Fatal("the stored resolver is not the one that was set")
	}
	if coreRoot.importMap == nil || *coreRoot.importMap != `{"imports":{"soksak":"http://soksak.core.localhost/soksak.js"}}` {
		t.Fatalf("import map %v", coreRoot.importMap)
	}
}

// contract: platform.windows.document-address.at-its-local-host
func TestASoksakAddressIsGivenAtTheLocalHostOfItsOwner(t *testing.T) {
	for _, address := range []struct{ named, given string }{
		{"soksak://probe/ui/page.html", "http://soksak.probe.localhost/ui/page.html"},
		{"soksak://core/modules/a%20b.js?v=1#top", "http://soksak.core.localhost/modules/a%20b.js?v=1#top"},
		{"soksak://probe/.binary/0123", "http://soksak.probe.localhost/.binary/0123"},
		{"soksak://probe", "http://soksak.probe.localhost/"},
		{"https://example.test/a", "https://example.test/a"},
		{"file:///C:/pages/a.html", "file:///C:/pages/a.html"},
	} {
		if given := webAddress(address.named); given != address.given {
			t.Errorf("webAddress(%q) = %q, want %q", address.named, given, address.given)
		}
	}
}

// contract: platform.windows.document-address.owner-of-a-request
func TestTheOwnerOfARequestIsTheNameUnderItsLocalHost(t *testing.T) {
	for _, request := range []struct{ address, owner, path string }{
		{"http://soksak.core.localhost/start.json", "core", "/start.json"},
		{"http://soksak.probe.localhost/ui/page.html?v=1", "probe", "/ui/page.html"},
		{"http://soksak.probe.localhost", "probe", "/"},
		{"http://soksak.localhost/core/start.json", "", ""},
		{"http://probe.localhost/ui/page.html", "", ""},
		{"https://soksak.probe.localhost/ui/page.html", "", ""},
		{"soksak://probe/ui/page.html", "", ""},
	} {
		if owner, path := ownerOfRequest(request.address); owner != request.owner || path != request.path {
			t.Errorf("ownerOfRequest(%q) = %q, %q, want %q, %q", request.address, owner, path, request.owner, request.path)
		}
	}
}

// contract: platform.windows.view-import-map.at-the-local-hosts
func TestTheViewImportMapIsKeptAtTheLocalHosts(t *testing.T) {
	coreRoot.Lock()
	saved := coreRoot.importMap
	coreRoot.Unlock()
	t.Cleanup(func() {
		coreRoot.Lock()
		coreRoot.importMap = saved
		coreRoot.Unlock()
	})
	if err := (implementation{}).SetViewImportMap(`{"imports":{"soksak":"soksak://core/soksak.js","@soksak/shared/":"soksak://core/shared/"}}`); err != nil {
		t.Fatal(err)
	}
	coreRoot.Lock()
	kept := coreRoot.importMap
	coreRoot.Unlock()
	want := `{"imports":{"@soksak/shared/":"http://soksak.core.localhost/shared/","soksak":"http://soksak.core.localhost/soksak.js"}}`
	if kept == nil || *kept != want {
		t.Fatalf("import map %v, want %s", kept, want)
	}
	for _, refused := range []string{`[]`, `{"imports":{"soksak":1}}`, `{"imports":null}`, `{}`} {
		if err := (implementation{}).SetViewImportMap(refused); err == nil || err.Error() != "the view import map is not a JSON object of string imports" {
			t.Errorf("SetViewImportMap(%s) = %v, want the refusal of its form", refused, err)
		}
	}
}

// regionBound bounds the waits of the region tests for WebView2: the first environment of a test process starts a browser process,
// and on Windows 10 the browser process of a new data store directory ended 6 to 14 seconds after its last controller closed, and
// that of a directory that a browser process used before in 3 to 4 seconds.
const regionBound = 30 * time.Second

// webviewGetBrowserProcessID is the slot of ICoreWebView2::get_BrowserProcessId.
const webviewGetBrowserProcessID = 37

// runMessagesWithin runs the messages of the thread of the test until ended holds or bound passed, and tells whether ended holds.
// WebView2 delivers its completions and its events through the messages of the thread that created the environment. ended reads the
// messages that the thread ran, or the state of the objects of handles, at whose signal the wait also returns: the end of a process is
// no message of the thread.
func runMessagesWithin(bound time.Duration, ended func() bool, handles ...sys.Handle) bool {
	start := time.Now()
	var first uintptr
	if len(handles) > 0 {
		first = uintptr(unsafe.Pointer(&handles[0]))
	}
	for !ended() && time.Since(start) < bound {
		rest := bound - time.Since(start)
		// The wait returns at the next message of the thread, at the signal of a handle or after the rest of the time, so the loop takes
		// no turn without one.
		procMsgWaitForMultipleObjects.Call(uintptr(len(handles)), first, 0, uintptr(rest.Milliseconds()), qsAllInput)
		var message [48]byte // MSG
		for {
			if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
				break
			}
			procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
			procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
		}
	}
	return ended()
}

// regionStates receives the states that a region sends, in order.
type regionStates struct {
	last regionState
	all  []regionState
}

// wait runs the messages of the thread until the last state that the region sent holds, and fails the test after regionBound.
func (s *regionStates) wait(t *testing.T, what string, holds func(regionState) bool) regionState {
	t.Helper()
	if !runMessagesWithin(regionBound, func() bool { return len(s.all) > 0 && holds(s.last) }) {
		t.Fatalf("the region did not reach %s within %s; its last state is %+v", what, regionBound, s.last)
	}
	return s.last
}

// testRegionHost creates a test window with its native view and a surface host of 400 by 300 in it.
func testRegionHost(t *testing.T) unsafe.Pointer {
	t.Helper()
	window := platform.Window(testWindow(t))
	if (implementation{}).NativeView(window) == nil {
		t.Fatal("the test window has no native view")
	}
	surface, err := implementation{}.CreateSurface(window)
	if err != nil {
		t.Fatalf("the surface host was not created: %v", err)
	}
	implementation{}.SetSurfaceBounds(surface, 0, 0, 400, 300)
	return surface
}

// regionBrowser is the browser process of the regions of one data store directory in a test: its identifier and a handle that the
// test opened while a region ran in it, so the handle names that process and no later one.
type regionBrowser struct {
	id     uint32
	handle sys.Handle
}

// hold opens the browser process of the web view of region once.
func (b *regionBrowser) hold(t *testing.T, region *documentRegion) {
	t.Helper()
	if b.handle != 0 {
		return
	}
	if result := comCall(region.core, webviewGetBrowserProcessID, uintptr(unsafe.Pointer(&b.id))); failedResult(result) || b.id == 0 {
		t.Fatal(resultError("the web view of the region names no browser process: get_BrowserProcessId", result))
	}
	handle, err := sys.OpenProcess(sys.SYNCHRONIZE, false, b.id)
	if err != nil {
		t.Fatalf("the browser process %d of WebView2: %v", b.id, err)
	}
	b.handle = handle
}

// endRegionEnvironment closes at the end of the test each region of directory that the test left open, releases the environment of
// directory and waits for the end of its browser process, so no process of WebView2 outlives the test, while the thread runs the
// messages that the close of its controllers sends.
func endRegionEnvironment(t *testing.T, directory string, browser *regionBrowser) {
	t.Cleanup(func() {
		documentRegions.Lock()
		var open []unsafe.Pointer
		for document, region := range documentRegions.of {
			if region.options.Directory == directory {
				open = append(open, document)
			}
		}
		documentRegions.Unlock()
		for _, document := range open {
			implementation{}.CloseDocument(document)
		}
		entry := regionEnvironments[directory]
		delete(regionEnvironments, directory)
		if entry != nil && entry.environment != 0 {
			comCall(entry.environment, slotRelease)
		}
		if browser.handle == 0 {
			return
		}
		defer sys.CloseHandle(browser.handle)
		ended := func() bool {
			event, err := sys.WaitForSingleObject(browser.handle, 0)
			return err == nil && event == sys.WAIT_OBJECT_0
		}
		if !runMessagesWithin(regionBound, ended, browser.handle) {
			t.Errorf("the browser process %d of WebView2 did not end within %s", browser.id, regionBound)
		}
	})
}

// fixtureAddress is the file address of a page of the testdata folder.
func fixtureAddress(t *testing.T, name string) string {
	t.Helper()
	path, err := filepath.Abs(filepath.Join("testdata", name))
	if err != nil {
		t.Fatal(err)
	}
	return "file:///" + filepath.ToSlash(path)
}

// contract: host.document.creation-error-states-the-cause
func TestARefusedCreationOfADocumentRegionStatesItsCause(t *testing.T) {
	surface := testRegionHost(t)
	window := pointerWindow(surface)
	directory := t.TempDir()
	for _, refused := range []struct {
		surface unsafe.Pointer
		options platform.DocumentOptions
		cause   string
	}{
		{windowPointer(0), platform.DocumentOptions{Directory: directory, Plugin: "probe"}, "the document region: 0x0 is no surface host"},
		{surface, platform.DocumentOptions{Directory: "relative", Plugin: "probe"}, `the data store directory "relative" is not absolute`},
		{surface, platform.DocumentOptions{Directory: directory, Plugin: "pro\x00be"}, "the plugin id contains NUL"},
	} {
		_, err := implementation{}.CreateDocument(refused.surface, refused.options, func(string) {})
		if want := "cannot create a document view in this surface: " + refused.cause; err == nil || err.Error() != want {
			t.Errorf("the creation in %#x with %+v failed with %v, want %q", window, refused.options, err, want)
		}
	}
}

// contract: platform.windows.document-region.webview2-in-its-surface-host
func TestADocumentRegionIsAWebView2InItsSurfaceHostThatLoadsAndMovesInItsHistory(t *testing.T) {
	surface := testRegionHost(t)
	directory := t.TempDir()
	browser := &regionBrowser{}
	endRegionEnvironment(t, directory, browser)
	states := &regionStates{}
	document, err := implementation{}.CreateDocument(surface, platform.DocumentOptions{Directory: directory, Plugin: "probe", Label: "probe"},
		func(text string) {
			var state regionState
			if err := json.Unmarshal([]byte(text), &state); err != nil {
				panic(fmt.Sprintf("the state of the region is not JSON: %v: %s", err, text))
			}
			states.last = state
			states.all = append(states.all, state)
		})
	if err != nil {
		t.Fatal(err)
	}
	region := documentRegionOf(document)
	// The host places, styles and loads the region before WebView2 created its controller, which takes each of them when it comes.
	implementation{}.PlaceDocument(document, 10, 20, 30, 40, true)
	implementation{}.SetDocumentAppearance(document, false)
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-first.html")) {
		t.Fatal("the region refused a file address")
	}
	first := states.wait(t, "the load of the first page", func(s regionState) bool { return s.Title == "first light" && s.Scroll.Y == 100 && !s.Loading })
	browser.hold(t, region)
	if !strings.HasSuffix(first.URL, "/region-first.html") || first.Progress != 1 || first.Error != nil || first.Navigations != 1 {
		t.Errorf("the state after the first load is %+v", first)
	}
	states.wait(t, "the history of the first page", func(s regionState) bool { return len(s.History.Entries) == 1 && s.History.Index == 0 })
	var bounds rect
	if result := comCall(region.controller, controllerGetBounds, uintptr(unsafe.Pointer(&bounds))); failedResult(result) {
		t.Fatal(resultError("get_Bounds", result))
	}
	dpi, _, _ := procGetDpiForWindow.Call(pointerWindow(surface))
	scale := float64(dpi) / 96
	var client rect
	procGetClientRect.Call(pointerWindow(surface), uintptr(unsafe.Pointer(&client)))
	want := rect{left: int32(math.Round(10 * scale)), top: int32(math.Round(20 * scale)),
		right: client.right - int32(math.Round(30*scale)), bottom: client.bottom - int32(math.Round(40*scale))}
	if bounds != want {
		t.Errorf("the bounds of the region are %+v, want %+v in the host of %+v at the scale %v", bounds, want, client, scale)
	}
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-second.html")) {
		t.Fatal("the region refused a second file address")
	}
	second := states.wait(t, "the load of the second page", func(s regionState) bool {
		return s.Title == "second" && !s.Loading && len(s.History.Entries) == 2 && s.History.Index == 1
	})
	if !second.CanGoBack || second.CanGoForward || second.Navigations != 2 {
		t.Errorf("the state after the second load is %+v", second)
	}
	if !(implementation{}).GoDocument(document, goBack, 0) {
		t.Fatal("the region did not go back")
	}
	states.wait(t, "the first page again", func(s regionState) bool {
		return strings.HasSuffix(s.URL, "/region-first.html") && !s.Loading && s.History.Index == 0 && s.CanGoForward
	})
	if (implementation{}).GoDocument(document, goEntry, 5) {
		t.Error("the region went to an entry outside its history")
	}
	if !(implementation{}).GoDocument(document, goEntry, 1) {
		t.Fatal("the region did not go to the next entry")
	}
	states.wait(t, "the second page again", func(s regionState) bool { return s.History.Index == 1 && s.Title == "second" && !s.Loading })
	if !(implementation{}).GoDocument(document, goBack, 0) {
		t.Fatal("the region did not go back again")
	}
	states.wait(t, "the first page once more", func(s regionState) bool { return s.History.Index == 0 && !s.Loading })
	implementation{}.SetDocumentAppearance(document, true)
	if !(implementation{}).GoDocument(document, goReload, 0) {
		t.Fatal("the region did not reload")
	}
	states.wait(t, "the dark scheme of the first page", func(s regionState) bool { return s.Title == "first dark" && !s.Loading })
	for _, zoom := range []struct {
		value float64
		taken bool
	}{{1.5, true}, {0, false}, {-1, false}, {math.NaN(), false}, {math.Inf(1), false}} {
		if taken := (implementation{}).ZoomDocument(document, zoom.value); taken != zoom.taken {
			t.Errorf("the zoom %v was taken %v, want %v", zoom.value, taken, zoom.taken)
		}
	}
	for _, address := range []string{"javascript:void(0)", "about:blank", "no address"} {
		if (implementation{}).LoadDocument(document, address) {
			t.Errorf("the region loaded %q", address)
		}
	}
	implementation{}.CloseDocument(document)
	if (implementation{}).LoadDocument(document, fixtureAddress(t, "region-first.html")) {
		t.Error("a closed region loaded an address")
	}
}
