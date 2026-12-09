//go:build windows

package windows

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/wailsapp/go-webview2/webviewloader"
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

// infinite is INFINITE, the wait of MsgWaitForMultipleObjects that ends only at a message or a signal.
const infinite = 0xFFFFFFFF

// runRegionMessages runs the messages of the thread of the test until ended holds. WebView2 delivers its completions and its events
// through the messages of the thread that created the environment. ended reads the messages that the thread ran, or the state of the
// objects of handles, at whose signal the wait also returns: the end of a process is no message of the thread. The wait has no bound
// of its own, because each outcome that it waits for signals: the limit of the test run ends a test whose outcome never comes, with
// the stacks of its goroutines.
func runRegionMessages(ended func() bool, handles ...sys.Handle) {
	var first uintptr
	if len(handles) > 0 {
		first = uintptr(unsafe.Pointer(&handles[0]))
	}
	for !ended() {
		// The wait returns at the next message of the thread or at the signal of a handle, so the loop takes no turn without one.
		procMsgWaitForMultipleObjects.Call(uintptr(len(handles)), first, 0, infinite, qsAllInput)
		var message [48]byte // MSG
		for {
			if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
				break
			}
			procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
			procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
		}
	}
}

// regionStates receives the states that a region sends, in order.
type regionStates struct {
	last regionState
	all  []regionState
}

// wait runs the messages of the thread until the last state that the region sent holds. It writes what it waits for to the log of
// the test first, so a test that the limit of its run ends names the state that did not come.
func (s *regionStates) wait(t *testing.T, what string, holds func(regionState) bool) regionState {
	t.Helper()
	t.Logf("waiting for %s", what)
	runRegionMessages(func() bool { return len(s.all) > 0 && holds(s.last) })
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

// browserID returns the browser process of the web view of region.
func browserID(t *testing.T, region *documentRegion) uint32 {
	t.Helper()
	var id uint32
	if result := comCall(region.core, webviewGetBrowserProcessID, uintptr(unsafe.Pointer(&id))); failedResult(result) || id == 0 {
		t.Fatal(resultError("the web view of the region names no browser process: get_BrowserProcessId", result))
	}
	return id
}

// endRegionEnvironment closes at the end of the test each region of directory that the test left open and releases the environment of
// directory that the thread of the test created. The holder of the shared directory keeps its browser process running, and the end of
// the test process waits for its end (endRegionStore).
func endRegionEnvironment(t *testing.T, directory string) {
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
	})
}

// regionStore is the data store directory that the region tests of the test process share, with the holder of its browser process:
// a controller in a hidden window of a thread of its own, which keeps the one browser process of the directory running from the first
// region test to the end of the process. WebView2 ends a browser process 3 to 14 seconds after its last controller closed, so without
// the holder each test waited for that end or started a new browser process. Each test creates the environment of its regions on its
// own thread, in the single-threaded apartment of that thread, and the environments of one directory share its browser process.
var regionStore struct {
	once      sync.Once
	directory string
	err       error
	// end asks the thread of the holder to close it, and ended receives the end of the browser process and of the directory.
	end   sys.Handle
	ended chan error
}

// regionDirectory returns the shared data store directory of the region tests, and starts the holder of its browser process at the first
// call.
func regionDirectory(t *testing.T) string {
	t.Helper()
	regionStore.once.Do(func() {
		regionStore.directory, regionStore.err = os.MkdirTemp("", "soksak-test-regions-")
		if regionStore.err != nil {
			return
		}
		regionStore.end, regionStore.err = sys.CreateEvent(nil, 1, 0, nil)
		if regionStore.err != nil {
			return
		}
		started := make(chan error)
		regionStore.ended = make(chan error, 1)
		go holdRegionBrowser(regionStore.directory, started)
		regionStore.err = <-started
	})
	if regionStore.err != nil {
		t.Fatalf("the shared data store directory of the region tests: %v", regionStore.err)
	}
	return regionStore.directory
}

// holderCompletion receives the environment of the holder.
type holderCompletion struct{ created chan uintptr }

// EnvironmentCompleted gives the new environment of the holder, 0 for a failed creation, to its thread.
func (c holderCompletion) EnvironmentCompleted(result webviewloader.HRESULT, created *webviewloader.ICoreWebView2Environment) webviewloader.HRESULT {
	if result < 0 || created == nil {
		c.created <- 0
		return 0
	}
	created.AddRef()
	c.created <- uintptr(unsafe.Pointer(created))
	return 0
}

// holdRegionBrowser runs the holder of the browser process of directory on a thread of its own: it creates an environment and a
// controller in a hidden window, reports its start, runs the messages of the thread until the end is asked, closes the controller,
// releases the environment, waits for the end of the browser process and removes the directory.
func holdRegionBrowser(directory string, started chan<- error) {
	// A holder that did not start ends at once, and the end of the process reports its failure again.
	failed := func(err error) {
		started <- err
		regionStore.ended <- err
	}
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		failed(fmt.Errorf("the COM apartment of the holder: %w", err))
		return
	}
	defer sys.CoUninitialize()
	created := make(chan uintptr, 1)
	if err := webviewloader.CreateCoreWebView2EnvironmentWithOptions(holderCompletion{created: created},
		webviewloader.WithUserDataFolder(directory), webviewloader.WithAdditionalBrowserArguments(regionBrowserArguments)); err != nil {
		failed(fmt.Errorf("the environment of the holder: %w", err))
		return
	}
	var environment uintptr
	answered := false
	runRegionMessages(func() bool {
		select {
		case environment = <-created:
			answered = true
		default:
		}
		return answered
	})
	if environment == 0 {
		failed(errors.New("the environment of the holder was not created"))
		return
	}
	release := func() {
		if environment != 0 {
			comCall(environment, slotRelease)
			environment = 0
		}
	}
	defer release()
	window, err := createWindow("soksak-test-region-holder", procDefWindowProcW.Addr(), 0, 0)
	if err != nil {
		failed(fmt.Errorf("the window of the holder: %w", err))
		return
	}
	defer procDestroyWindow.Call(window)
	var controller uintptr
	var controllerErr error
	answered = false
	handler := newHandler(handlerVtables().valued, func(result, created uintptr) {
		answered = true
		if failedResult(result) || created == 0 {
			controllerErr = resultError("CreateCoreWebView2Controller", result)
			return
		}
		comCall(created, slotAddRef)
		controller = created
	})
	defer comCall(handler, slotRelease)
	if result := comCall(environment, environmentCreateController, window, handler); failedResult(result) {
		failed(fmt.Errorf("the controller of the holder: %w", resultError("CreateCoreWebView2Controller", result)))
		return
	}
	runRegionMessages(func() bool { return answered })
	if controllerErr != nil {
		failed(fmt.Errorf("the controller of the holder: %w", controllerErr))
		return
	}
	browser, err := browserOf(controller)
	if err != nil {
		comCall(controller, controllerClose)
		comCall(controller, slotRelease)
		failed(fmt.Errorf("the browser process of the holder: %w", err))
		return
	}
	defer sys.CloseHandle(browser)
	started <- nil
	ended := func(handle sys.Handle) func() bool {
		return func() bool {
			event, err := sys.WaitForSingleObject(handle, 0)
			return err == nil && event == sys.WAIT_OBJECT_0
		}
	}
	// The signal of the end event and of the handle of the browser process are the events of the waits, so neither has a bound of its own.
	runRegionMessages(ended(regionStore.end), regionStore.end)
	var closeErr error
	if result := comCall(controller, controllerClose); failedResult(result) {
		closeErr = resultError("the close of the controller of the holder", result)
	}
	comCall(controller, slotRelease)
	// The environment keeps the browser process running, so the holder releases it before the wait.
	release()
	runRegionMessages(ended(browser), browser)
	regionStore.ended <- errors.Join(closeErr, os.RemoveAll(directory))
}

// endRegionStore closes the holder of the shared data store directory of the region tests, when a test started it, and returns when
// the browser process of the directory ended and the directory was removed.
func endRegionStore() error {
	if regionStore.ended == nil {
		return nil
	}
	if err := sys.SetEvent(regionStore.end); err != nil {
		return fmt.Errorf("the end of the holder of the region tests: %w", err)
	}
	return <-regionStore.ended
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

// contract: platform.windows.document-region.created-in-an-open-apartment
func TestARegionIsCreatedOnAThreadWhoseApartmentIsOpen(t *testing.T) {
	surface := testRegionHost(t)
	// The UI thread of a framework joined the single-threaded apartment before the first region.
	apartment(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	if !(implementation{}).LoadDocument(document, "soksak://probe/second.html") {
		t.Fatal("the region refused soksak://probe/second.html")
	}
	states.wait(t, "the load of the page", func(s regionState) bool { return s.Title == "second" && !s.Loading })

	// A thread of the multithreaded apartment refuses the environment.
	refused := make(chan error)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		if err := sys.CoInitializeEx(0, sys.COINIT_MULTITHREADED); err != nil {
			refused <- fmt.Errorf("the multithreaded apartment: %w", err)
			return
		}
		defer sys.CoUninitialize()
		refused <- withEnvironment(filepath.Join(t.TempDir(), "other"), func(uintptr, error) {})
	}()
	if err := <-refused; err == nil || !strings.HasPrefix(err.Error(), "the COM apartment of the UI thread: ") {
		t.Errorf("the environment of a thread of the multithreaded apartment answered %v, want the refusal of its apartment", err)
	}
}

// The region tests of a test process run in one browser process: two tests in a row, each with the environment of its regions on its
// own thread in the data store directory of the region tests, find their regions in the same browser process.
// contract: platform.windows.document-region.tests-share-one-browser-process
func TestTheRegionTestsOfAProcessShareOneBrowserProcess(t *testing.T) {
	var browsers [2]uint32
	for index, name := range []string{"first", "second"} {
		t.Run(name, func(t *testing.T) {
			surface := testRegionHost(t)
			directory := regionDirectory(t)
			endRegionEnvironment(t, directory)
			document, states := openPluginRegion(t, surface, directory, "")
			if !(implementation{}).LoadDocument(document, "soksak://probe/second.html") {
				t.Fatal("the region refused soksak://probe/second.html")
			}
			states.wait(t, "the load of the page", func(s regionState) bool { return s.Title == "second" && !s.Loading })
			browsers[index] = browserID(t, documentRegionOf(document))
		})
	}
	if browsers[0] == 0 || browsers[0] != browsers[1] {
		t.Fatalf("the two region tests ran in the browser processes %v, want one", browsers)
	}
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
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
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

// contract: platform.windows.view-page.import-map-insertion
func TestTheViewImportMapGoesIntoAViewPageAsTheSharedCasesState(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "..", "plugin-api", "contract", "view-page.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases struct {
		Map   string `json:"map"`
		Cases []struct {
			Name   string  `json:"name"`
			Input  *string `json:"input"`
			Map    *string `json:"map"`
			Output *string `json:"output"`
			Error  *string `json:"error"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	if len(cases.Cases) == 0 {
		t.Fatal("the shared cases of the view page hold no case")
	}
	for _, c := range cases.Cases {
		importMap := &cases.Map
		if c.Map != nil {
			importMap = c.Map
		}
		page, err := insertViewImportMap(c.Input, importMap)
		switch {
		case c.Output != nil && (err != nil || page != *c.Output):
			t.Errorf("%s: the page is %q with %v, want %q", c.Name, page, err, *c.Output)
		case c.Error != nil && (err == nil || err.Error() != *c.Error):
			t.Errorf("%s: the insertion failed with %v, want %q", c.Name, err, *c.Error)
		}
	}
}

// requestAnswer is the answer of a request that a page of the plugin fixture reports in its title.
type requestAnswer struct {
	Status int     `json:"status"`
	Type   *string `json:"type"`
	Length *string `json:"length"`
	Body   string  `json:"body"`
	Failed string  `json:"failed"`
}

// notFoundRecords returns the texts of the records of plugin files not found since the record from.
func notFoundRecords(from int) []string {
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	var texts []string
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.record.error" && record.fields["where"] == "document view" {
			texts = append(texts, fmt.Sprint(record.fields["text"]))
		}
	}
	return texts
}

// contract: platform.windows.document-region.answers-its-local-host
func TestARegionAndAViewAnswerTheRequestsOfTheirLocalHosts(t *testing.T) {
	captureNativeRecords()
	folder, err := filepath.Abs(filepath.Join("testdata", "plugin"))
	if err != nil {
		t.Fatal(err)
	}
	coreRoot.Lock()
	savedResolve, savedMap := coreRoot.resolve, coreRoot.importMap
	var resolved []string
	coreRoot.resolve = func(plugin, path string) ([]byte, string, bool) {
		resolved = append(resolved, plugin+" "+path)
		if path == "/module.js" {
			return []byte("export default 1;"), "text/javascript", true
		}
		return nil, "", false
	}
	importMap := `{"imports":{"soksak":"http://soksak.core.localhost/soksak.js"}}`
	coreRoot.importMap = &importMap
	coreRoot.Unlock()
	t.Cleanup(func() {
		coreRoot.Lock()
		coreRoot.resolve, coreRoot.importMap = savedResolve, savedMap
		coreRoot.Unlock()
	})
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	open := func(channel, page string) *regionStates {
		states := &regionStates{}
		document, err := implementation{}.CreateDocument(surface, platform.DocumentOptions{Directory: directory, Folder: folder,
			Plugin: "probe", Label: "probe", Channel: channel}, func(text string) {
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
		if !(implementation{}).LoadDocument(document, "soksak://probe/"+page) {
			t.Fatalf("the region refused soksak://probe/%s", page)
		}
		return states
	}
	nativeRecords.Lock()
	from := len(nativeRecords.all)
	nativeRecords.Unlock()
	regionStates := open("", "region.html")
	reported := regionStates.wait(t, "the answers of the region page", func(s regionState) bool { return strings.HasPrefix(s.Title, "[") })
	var answers []requestAnswer
	if err := json.Unmarshal([]byte(reported.Title), &answers); err != nil || len(answers) != 5 {
		t.Fatalf("the region page reported %q: %v", reported.Title, err)
	}
	if file := answers[0]; file.Status != 200 || file.Type == nil || *file.Type != "text/css" || file.Body != "body{}" ||
		file.Length == nil || *file.Length != "6" {
		t.Errorf("the plugin file answered %+v, want 200 text/css of 6 bytes", file)
	}
	for index, what := range []string{"the missing file", "the path with an empty segment"} {
		if answer := answers[1+index]; answer.Status != 404 {
			t.Errorf("%s answered %+v, want 404", what, answer)
		}
	}
	for index, what := range []string{"the file of another owner", "the core root of a region"} {
		if answer := answers[3+index]; answer.Failed != "TypeError" {
			t.Errorf("%s answered %+v, want a failed request", what, answer)
		}
	}
	if len(resolved) != 0 {
		t.Errorf("a region called the core root resolver with %q", resolved)
	}
	viewStates := open("channel", "view.html")
	reported = viewStates.wait(t, "the answers of the view page", func(s regionState) bool { return strings.HasPrefix(s.Title, "[") })
	var view []json.RawMessage
	if err := json.Unmarshal([]byte(reported.Title), &view); err != nil || len(view) != 3 {
		t.Fatalf("the view page reported %q: %v", reported.Title, err)
	}
	if held := string(view[0]); held != jsonString(importMap) {
		t.Errorf("the view page holds the import map %s, want %s", held, importMap)
	}
	var module, refused requestAnswer
	if err := json.Unmarshal(view[1], &module); err != nil || module.Status != 200 || module.Body != "export default 1;" ||
		module.Type == nil || *module.Type != "text/javascript" {
		t.Errorf("the core root answered %s (%v), want 200 text/javascript", view[1], err)
	}
	if err := json.Unmarshal(view[2], &refused); err != nil || refused.Failed != "TypeError" {
		t.Errorf("the refused core root path answered %s (%v), want a failed request", view[2], err)
	}
	if strings.Join(resolved, ",") != "probe /module.js,probe /refused.js" {
		t.Errorf("the view called the core root resolver with %q", resolved)
	}
	// WebView2 requests /favicon.ico of each page, which declares no icon, on its own; the regions record no refusal of it.
	local := "http://soksak.probe.localhost"
	want := []string{"plugin file not found: " + local + "/missing.js", "plugin file not found: " + local + "/a//file.css",
		"plugin file not found: http://soksak.other.localhost/file.css", "plugin file not found: http://soksak.core.localhost/module.js"}
	if got := notFoundRecords(from); strings.Join(got, "\n") != strings.Join(want, "\n") {
		t.Errorf("the region recorded %q, want %q", got, want)
	}
}

// regionReport is the query reply of a region.
type regionReport struct {
	Media   bool    `json:"media"`
	Capture bool    `json:"capture"`
	Form    bool    `json:"form"`
	Error   *string `json:"error"`
}

// queryRegion asks the region of document for its report and runs the messages of the thread until it answers.
func queryRegion(t *testing.T, document unsafe.Pointer) (regionReport, string) {
	t.Helper()
	var reply *string
	implementation{}.QueryDocument(document, func(value string) { reply = &value })
	runRegionMessages(func() bool { return reply != nil })
	var report regionReport
	if err := json.Unmarshal([]byte(*reply), &report); err != nil {
		t.Fatalf("the query reply %q is not JSON: %v", *reply, err)
	}
	return report, *reply
}

// boxRegion measures the elements of the region of document that match selector and runs the messages of the thread until it answers.
func boxRegion(t *testing.T, document unsafe.Pointer, selector, properties string) string {
	t.Helper()
	var reply *string
	implementation{}.BoxDocument(document, selector, properties, func(value string) { reply = &value })
	t.Logf("waiting for the boxes of %q", selector)
	runRegionMessages(func() bool { return reply != nil })
	return *reply
}

// callRegion calls method of the DevTools Protocol of region and runs the messages of the thread until it answers.
func callRegion(t *testing.T, region *documentRegion, method, params string) string {
	t.Helper()
	var answer *string
	if err := region.devTools(method, params, func(text string) { answer = &text }); err != nil {
		t.Fatal(err)
	}
	t.Logf("waiting for the answer of %s", method)
	runRegionMessages(func() bool { return answer != nil })
	return *answer
}

// typeInRegion presses the left button at x and y of the region in CSS pixels, which focuses the field there, and types a letter
// into it, so the field receives a trusted input event.
func typeInRegion(t *testing.T, region *documentRegion, x, y float64) {
	t.Helper()
	for _, kind := range []string{"mousePressed", "mouseReleased"} {
		callRegion(t, region, "Input.dispatchMouseEvent",
			fmt.Sprintf(`{"type":%q,"x":%v,"y":%v,"button":"left","buttons":1,"clickCount":1}`, kind, x, y))
	}
	callRegion(t, region, "Input.insertText", `{"text":"a"}`)
}

// contract: platform.windows.document-region.answers-its-query-and-boxes
func TestARegionAnswersItsQueryItsBoxesAndItsInteractionState(t *testing.T) {
	folder, err := filepath.Abs(filepath.Join("testdata", "plugin"))
	if err != nil {
		t.Fatal(err)
	}
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	states := &regionStates{}
	document, err := implementation{}.CreateDocument(surface, platform.DocumentOptions{Directory: directory, Folder: folder,
		Plugin: "probe", Label: "probe"}, func(text string) {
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
	implementation{}.PlaceDocument(document, 0, 0, 0, 0, true)
	if reply := boxRegion(t, document, "#field", "[]"); reply != `{"error":"the document region shows no page"}` {
		t.Errorf("the boxes of a region that shows no page are %s", reply)
	}
	if report, reply := queryRegion(t, document); report.Error != nil || report.Media || report.Capture || report.Form {
		t.Errorf("the query of a region that shows no page is %s", reply)
	}
	if state, ok := (implementation{}).DocumentInteractionState(document); state != "" || !ok {
		t.Errorf("the interaction state of a region that shows no page is %q, %v, want empty", state, ok)
	}
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-form.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the form page and its frame", func(s regionState) bool { return s.Title == "form ready" && !s.Loading })
	callRegion(t, region, "Emulation.setFocusEmulationEnabled", `{"enabled":true}`)

	var boxes struct {
		Total     int  `json:"total"`
		Truncated bool `json:"truncated"`
		Boxes     []struct {
			X, Y, Width, Height float64
			Style               map[string]string
		} `json:"boxes"`
	}
	reply := boxRegion(t, document, "#field", `["width","display"]`)
	if err := json.Unmarshal([]byte(reply), &boxes); err != nil || boxes.Total != 1 || boxes.Truncated || len(boxes.Boxes) != 1 {
		t.Fatalf("the boxes of #field are %s", reply)
	}
	if box := boxes.Boxes[0]; box.X != 10 || box.Y != 20 || box.Width != 100 || box.Height != 30 ||
		box.Style["width"] != "100px" || box.Style["display"] != "block" || len(box.Style) != 2 {
		t.Errorf("the box of #field is %+v", box)
	}
	reply = boxRegion(t, document, ".item", "[]")
	if err := json.Unmarshal([]byte(reply), &boxes); err != nil || boxes.Total != 501 || !boxes.Truncated || len(boxes.Boxes) != 500 {
		t.Errorf("the boxes of .item hold %d of %d, truncated %v: %v", len(boxes.Boxes), boxes.Total, boxes.Truncated, err)
	}
	for _, refused := range []struct{ selector, properties, error string }{
		{"", "[]", "selector must not be empty"},
		{"#field", `["no-such-property"]`, "unknown style property no-such-property"},
		{"#field", `[1]`, "property must be a string"},
	} {
		if reply := boxRegion(t, document, refused.selector, refused.properties); reply != `{"error":`+jsonString(refused.error)+`}` {
			t.Errorf("the boxes of %q with %s are %s, want the refusal %q", refused.selector, refused.properties, reply, refused.error)
		}
	}
	var refusal struct{ Error string }
	if reply := boxRegion(t, document, "[", "[]"); json.Unmarshal([]byte(reply), &refusal) != nil ||
		!strings.HasPrefix(refusal.Error, "invalid selector [: ") {
		t.Errorf("the boxes of an invalid selector are %s", reply)
	}

	if report, reply := queryRegion(t, document); report.Error != nil || report.Media || report.Capture || report.Form {
		t.Errorf("the query of the loaded form page is %s", reply)
	}
	// The field of the frame of another site, which Chromium runs in a process of its own.
	typeInRegion(t, region, 60, 115)
	t.Log("waiting for the form flag of the frame of another site")
	runRegionMessages(func() bool { report, _ := queryRegion(t, document); return report.Form })
	navigations := states.last.Navigations
	if !(implementation{}).GoDocument(document, goReload, 0) {
		t.Fatal("the region did not reload")
	}
	states.wait(t, "the reloaded form page", func(s regionState) bool {
		return s.Navigations > navigations && s.Title == "form ready" && !s.Loading
	})
	if report, reply := queryRegion(t, document); report.Form {
		t.Errorf("the reload kept the form flag: %s", reply)
	}
	typeInRegion(t, region, 60, 35)
	t.Log("waiting for the form flag of the main frame")
	runRegionMessages(func() bool { report, _ := queryRegion(t, document); return report.Form })

	// An oscillator that a user gesture starts plays audible audio until its context closes.
	callRegion(t, region, "Runtime.evaluate", `{"expression":"window.tone = new AudioContext(); const o = tone.createOscillator(); `+
		`o.connect(tone.destination); o.start(); tone.resume()","userGesture":true,"awaitPromise":true}`)
	t.Log("waiting for the audible audio of the page")
	runRegionMessages(func() bool { report, _ := queryRegion(t, document); return report.Media })
	callRegion(t, region, "Runtime.evaluate", `{"expression":"tone.close()","awaitPromise":true}`)
	t.Log("waiting for the end of the audio of the page")
	runRegionMessages(func() bool { report, _ := queryRegion(t, document); return !report.Media })
	if report, reply := queryRegion(t, document); report.Capture || report.Error != nil {
		t.Errorf("the query of the page is %s", reply)
	}
	if state, ok := (implementation{}).DocumentInteractionState(document); state != "" || !ok {
		t.Errorf("the interaction state of the loaded region is %q, %v, want empty", state, ok)
	}

	implementation{}.CloseDocument(document)
	if _, reply := queryRegion(t, document); reply != `{"error":"the document region is closed"}` {
		t.Errorf("the query of a closed region is %s", reply)
	}
	if reply := boxRegion(t, document, "#field", "[]"); reply != `{"error":"the document region is closed"}` {
		t.Errorf("the boxes of a closed region are %s", reply)
	}
	if _, ok := (implementation{}).DocumentInteractionState(document); ok {
		t.Error("a closed region answered an interaction state")
	}
}

// procPrintRegionWindow is PrintWindow, through which a region test reads the pixels of its window as the system composes them.
var procPrintRegionWindow = user32.NewProc("PrintWindow")

// printWindowFullContent is PW_RENDERFULLCONTENT, which prints the windows of the process that the desktop window manager composes,
// the layered child windows included. On Windows 10 the drawing of a WebView2, which its browser process composes, printed as the
// white of its window, so a print reads the windows of the region and not its page.
const printWindowFullContent = 2

// showRegionHost shows the test window of the surface host of surface and the host, so the regions of the host draw.
func showRegionHost(t *testing.T, surface unsafe.Pointer) {
	t.Helper()
	root, _, _ := procGetAncestor.Call(pointerWindow(surface), gaRoot)
	// silent: ShowWindow answers whether the window was visible before, which the test does not judge.
	procShowWindow.Call(root, swShowNoActivate)
	implementation{}.SetSurfaceHiddenHandle(surface, false)
}

// printedRow returns the red, green and blue of each pixel of the row y of the client area of host from x 0 to width, as the
// system composes the window of the host.
func printedRow(t *testing.T, host uintptr, y, width int32) [][3]uint8 {
	t.Helper()
	root, _, _ := procGetAncestor.Call(host, gaRoot)
	frame, err := windowRect(root)
	if err != nil {
		t.Fatal(err)
	}
	section, err := newDIBSection(frame.right-frame.left, frame.bottom-frame.top)
	if err != nil {
		t.Fatal(err)
	}
	defer section.free()
	if printed, _, err := procPrintRegionWindow.Call(root, section.context, printWindowFullContent); printed == 0 {
		t.Fatalf("PrintWindow %#x: %v", root, err)
	}
	pixels := section.pixels()
	origin := [2]int32{}
	if done, _, err := procClientToScreen.Call(host, uintptr(unsafe.Pointer(&origin))); done == 0 {
		t.Fatalf("ClientToScreen %#x: %v", host, err)
	}
	row := make([][3]uint8, width)
	for x := range width {
		pixel := pixels[(origin[1]-frame.top+y)*section.width+origin[0]-frame.left+x]
		row[x] = [3]uint8{uint8(pixel >> 16), uint8(pixel >> 8), uint8(pixel)}
	}
	return row
}

// layeredWindowsOf returns the child windows of host with the style WS_EX_LAYERED.
func layeredWindowsOf(host uintptr) []uintptr {
	var layered []uintptr
	for _, child := range childrenFromTop(host) {
		if style, _, _ := procGetWindowLongPtrW.Call(child, gwlExStyle); style&wsExLayered != 0 {
			layered = append(layered, child)
		}
	}
	return layered
}

// regionScreenBounds returns the bounds of the controller of region in the coordinates of the screen.
func regionScreenBounds(t *testing.T, region *documentRegion) rect {
	t.Helper()
	var bounds rect
	if result := comCall(region.controller, controllerGetBounds, uintptr(unsafe.Pointer(&bounds))); failedResult(result) {
		t.Fatal(resultError("get_Bounds", result))
	}
	origin := [2]int32{}
	if done, _, err := procClientToScreen.Call(region.host, uintptr(unsafe.Pointer(&origin))); done == 0 {
		t.Fatalf("ClientToScreen %#x: %v", region.host, err)
	}
	return rect{left: bounds.left + origin[0], top: bounds.top + origin[1], right: bounds.right + origin[0], bottom: bounds.bottom + origin[1]}
}

// gray tells whether each channel of pixel lies between from and to.
func gray(pixel [3]uint8, from, to uint8) bool {
	for _, channel := range pixel {
		if channel < from || channel > to {
			return false
		}
	}
	return true
}

// contract: platform.windows.document-region.blurred-still-while-a-dialog-is-open
func TestARegionShowsABlurredStillOfItselfWhileADialogIsOpen(t *testing.T) {
	holdDesktop(t)
	surface := testRegionHost(t)
	host := pointerWindow(surface)
	showRegionHost(t, surface)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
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
	// The dialog is open before the region has a controller, so the region captures itself at the end of its first load.
	implementation{}.SetDocumentBackground(document, true)
	implementation{}.PlaceDocument(document, 0, 0, 0, 0, true)
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-edge.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the load of the edge page", func(s regionState) bool { return s.Title == "edge" && !s.Loading })
	waitForBlur := func(step string) uintptr {
		t.Helper()
		t.Logf("waiting for the blurred still %s", step)
		runRegionMessages(func() bool { layered := layeredWindowsOf(host); return len(layered) == 1 && isShown(layered[0]) })
		blur := layeredWindowsOf(host)[0]
		if top := childrenFromTop(host)[0]; top != blur {
			t.Errorf("%s: the top child window of the host is %#x, not the blurred still %#x", step, top, blur)
		}
		if frame, err := windowRect(blur); err != nil || frame != regionScreenBounds(t, region) {
			t.Errorf("%s: the blurred still lies at %+v (%v), want the bounds of the region %+v", step, frame, err, regionScreenBounds(t, region))
		}
		return blur
	}
	dpi, _, _ := procGetDpiForWindow.Call(host)
	scale := float64(dpi) / 96
	edge := int32(math.Round(200 * scale))
	reach := int32(math.Ceil(5 * 3 * scale))
	middle := int32(math.Round(150 * scale))
	requireBlurred := func(step string) {
		t.Helper()
		row := printedRow(t, host, middle, int32(math.Round(400*scale)))
		if !gray(row[edge-1], 32, 223) || !gray(row[edge], 32, 223) {
			t.Errorf("%s: the edge of the page shows %v and %v, want the gray of a blur", step, row[edge-1], row[edge])
		}
		if !gray(row[edge-reach], 0, 15) || !gray(row[edge+reach], 240, 255) {
			t.Errorf("%s: the page shows %v and %v away from the edge, want black and white", step, row[edge-reach], row[edge+reach])
		}
	}
	first := waitForBlur("of the first load")
	requireBlurred("the first load")

	implementation{}.SetDocumentBackground(document, false)
	if exists, _, _ := procIsWindow.Call(first); exists != 0 || len(layeredWindowsOf(host)) != 0 {
		t.Fatalf("the clear of the background left the blurred still %#x", first)
	}

	// A loaded region captures itself at the set of the background.
	implementation{}.SetDocumentBackground(document, true)
	second := waitForBlur("of the loaded region")
	requireBlurred("the loaded region")
	implementation{}.PlaceDocument(document, 0, 0, 100, 0, true)
	if frame, err := windowRect(second); err != nil || frame != regionScreenBounds(t, region) {
		t.Errorf("the placed blurred still lies at %+v (%v), want the bounds of the region %+v", frame, err, regionScreenBounds(t, region))
	}
	implementation{}.PlaceDocument(document, 0, 0, 100, 0, false)
	if isShown(second) {
		t.Error("the blurred still of a hidden region shows")
	}
	implementation{}.CloseDocument(document)
	if exists, _, _ := procIsWindow.Call(second); exists != 0 {
		t.Errorf("the close of the region left the blurred still %#x", second)
	}
}

// openPluginRegion creates a region of the plugin fixture in surface with the data store directory, and returns it with the states
// that it sends.
func openPluginRegion(t *testing.T, surface unsafe.Pointer, directory, channel string) (unsafe.Pointer, *regionStates) {
	t.Helper()
	folder, err := filepath.Abs(filepath.Join("testdata", "plugin"))
	if err != nil {
		t.Fatal(err)
	}
	states := &regionStates{}
	document, err := implementation{}.CreateDocument(surface, platform.DocumentOptions{Directory: directory, Folder: folder,
		Plugin: "probe", Label: "probe", Channel: channel}, func(text string) {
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
	return document, states
}

// regionTexts receives the texts that a receiver of a region gets, in order.
type regionTexts struct{ all []string }

// receive keeps a text.
func (r *regionTexts) receive(text string) { r.all = append(r.all, text) }

// holding returns the number of texts that hold fragment.
func (r *regionTexts) holding(fragment string) int {
	found := 0
	for _, text := range r.all {
		if strings.Contains(text, fragment) {
			found++
		}
	}
	return found
}

// wait runs the messages of the thread until a text holds fragment.
func (r *regionTexts) wait(t *testing.T, fragment string) {
	t.Helper()
	t.Logf("waiting for a text that holds %s", fragment)
	runRegionMessages(func() bool { return r.holding(fragment) > 0 })
}

// infoRecords returns the texts of the info records of where since the record from.
func infoRecords(from int, where string) []string {
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	var texts []string
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.record.info" && record.fields["where"] == where {
			texts = append(texts, fmt.Sprint(record.fields["text"]))
		}
	}
	return texts
}

// contract: platform.windows.document-region.messages-and-posts
func TestARegionDeliversTheMessagesOfItsPluginDocumentAndItsPosts(t *testing.T) {
	captureNativeRecords()
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	messages := &regionTexts{}
	if err := (implementation{}).SetDocumentMessage(document, messages.receive); err != nil {
		t.Fatal(err)
	}
	if (implementation{}).PostDocument(document, `{"echo":"early"}`) {
		t.Error("a post before the first commit ran")
	}
	nativeRecords.Lock()
	from := len(nativeRecords.all)
	nativeRecords.Unlock()
	if !(implementation{}).LoadDocument(document, "soksak://probe/messages.html") {
		t.Fatal("the region refused soksak://probe/messages.html")
	}
	states.wait(t, "the load of the page of messages", func(s regionState) bool { return s.Title == "messages" && !s.Loading })
	messages.wait(t, "ArrayBuffer")
	if want := `{"error":"the message holds an ArrayBuffer, which is not JSON"}`; messages.all[0] != want {
		t.Errorf("the message that is not plain JSON arrived as %s, want %s", messages.all[0], want)
	}
	want := "message without data: the message holds an ArrayBuffer, which is not JSON (http://soksak.probe.localhost/messages.html)"
	if got := infoRecords(from, "document view"); len(got) != 1 || got[0] != want {
		t.Errorf("the region recorded %q, want %q", got, want)
	}

	// The host posts JSON text, which the page receives as a value and answers.
	if !(implementation{}).PostDocument(document, `{"echo":"x"}`) {
		t.Fatal("a post to the plugin document did not run")
	}
	messages.wait(t, "echoed")
	if messages.holding(`{"message":{"echo":"x"}}`) != 1 || messages.holding(`{"message":{"echoed":"x"}}`) != 1 {
		t.Errorf("the page sent %q, want the posted message and its answer once each", messages.all)
	}
	if !(implementation{}).PostDocument(document, "{") {
		t.Fatal("a post of text that is not JSON did not run")
	}
	messages.wait(t, `{"error":"post failed: SyntaxError: `)
	if (implementation{}).PostDocument(document, "\xff\xfe") {
		t.Error("a post of text that is not UTF-8 ran")
	}

	// The host posts to no document of an address that is not at the local host of the plugin of the region.
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-second.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the load of a file page", func(s regionState) bool { return s.Title == "second" && !s.Loading })
	if (implementation{}).PostDocument(document, `{"echo":"x"}`) {
		t.Error("a post to a document of a file address ran")
	}
	implementation{}.CloseDocument(document)
	if (implementation{}).PostDocument(document, `{"echo":"x"}`) {
		t.Error("a post to a closed region ran")
	}
}

// pressInRegion presses and releases button at x and y of the region in CSS pixels.
func pressInRegion(t *testing.T, region *documentRegion, button string, x, y float64) {
	t.Helper()
	buttons := map[string]int{"left": 1, "right": 2}[button]
	for _, kind := range []string{"mousePressed", "mouseReleased"} {
		callRegion(t, region, "Input.dispatchMouseEvent",
			fmt.Sprintf(`{"type":%q,"x":%v,"y":%v,"button":%q,"buttons":%d,"clickCount":1}`, kind, x, y, button, buttons))
	}
}

// contract: platform.windows.document-region.press-is-a-click-event
func TestAPressOfTheLeftButtonOnARegionIsAClickEvent(t *testing.T) {
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	region := documentRegionOf(document)
	events := &regionTexts{}
	if err := (implementation{}).SetDocumentEvent(document, events.receive); err != nil {
		t.Fatal(err)
	}
	implementation{}.PlaceDocument(document, 0, 0, 0, 0, true)
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-form.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the form page and its frame", func(s regionState) bool { return s.Title == "form ready" && !s.Loading })
	// A press of the right button is no event. The binding of the main frame reports a press before the DevTools Protocol answers its
	// dispatch, so the events of the presses in the main frame come in their order.
	pressInRegion(t, region, "right", 60, 35)
	pressInRegion(t, region, "left", 60, 35)
	events.wait(t, `"click"`)
	if len(events.all) != 1 {
		t.Errorf("the presses of the right and the left button sent the events %q, want one click", events.all)
	}
	// The field of the frame of another site, which Chromium runs in a process of its own and reports through its own session.
	pressInRegion(t, region, "left", 60, 115)
	t.Log("waiting for the event of the press in the frame of another site")
	runRegionMessages(func() bool { return len(events.all) >= 2 })
	if want := []string{`{"type":"click"}`, `{"type":"click"}`}; strings.Join(events.all, ",") != strings.Join(want, ",") {
		t.Errorf("the region sent the events %q, want %q", events.all, want)
	}
	implementation{}.CloseDocument(document)
	if err := (implementation{}).SetDocumentEvent(document, events.receive); err == nil {
		t.Error("a closed region took an event receiver")
	}
}

// contract: platform.windows.document-region.streams
func TestARegionSendsItsElementAndRequestStreams(t *testing.T) {
	captureNativeRecords()
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	region := documentRegionOf(document)
	streams := &regionTexts{}
	if err := (implementation{}).SetDocumentStream(document, streams.receive); err != nil {
		t.Fatal(err)
	}
	if !(implementation{}).LoadDocument(document, "soksak://probe/streams.html") {
		t.Fatal("the region refused soksak://probe/streams.html")
	}
	states.wait(t, "the load of the page of streams", func(s regionState) bool { return s.Title == "streams" && !s.Loading })

	// The element stream sends a snapshot and no further one until the host acknowledges it.
	if (implementation{}).SetDocumentStreamOn(document, "bogus", true) {
		t.Error("an unknown stream turned on")
	}
	if !(implementation{}).SetDocumentStreamOn(document, "elements", true) {
		t.Fatal("the element stream did not turn on")
	}
	streams.wait(t, `"seq":1`)
	snapshot := streams.all[0]
	for _, fragment := range []string{`"stream":"elements"`, `"type":"snapshot"`, `{"node":1,"depth":0,"tag":"html","id":"","class":""}`,
		`"tag":"div","id":"box","class":"a b"`, `"truncated":false`} {
		if !strings.Contains(snapshot, fragment) {
			t.Errorf("the snapshot %s does not hold %s", snapshot, fragment)
		}
	}
	callRegion(t, region, "Runtime.evaluate", `{"expression":"document.body.appendChild(document.createElement('section')); `+
		`document.body.appendChild(document.createElement('aside'))"}`)
	callRegion(t, region, "Runtime.evaluate", `{"expression":"document.body.appendChild(document.createElement('footer'))"}`)
	if streams.holding(`"type":"snapshot"`) != 1 {
		t.Errorf("a snapshot came before the acknowledgement: %q", streams.all)
	}
	nativeRecords.Lock()
	from := len(nativeRecords.all)
	nativeRecords.Unlock()
	if (implementation{}).AckDocumentStream(document, 9) {
		t.Error("an acknowledgement of a snapshot that was not sent was taken")
	}
	want := "the elements snapshot 9 of http://soksak.probe.localhost/streams.html is not sent"
	if got := streamRecords(from); len(got) != 1 || got[0] != want {
		t.Errorf("the region recorded %q, want %q", got, want)
	}
	if !(implementation{}).AckDocumentStream(document, 1) {
		t.Fatal("the acknowledgement of the snapshot was not taken")
	}
	streams.wait(t, `"seq":2`)
	if last := streams.all[len(streams.all)-1]; !strings.Contains(last, `"tag":"footer"`) || !strings.Contains(last, `"tag":"section"`) {
		t.Errorf("the next snapshot %s does not hold every change made meanwhile", last)
	}
	if streams.holding(`"type":"snapshot"`) != 2 {
		t.Errorf("the changes made meanwhile made more than one snapshot: %q", streams.all)
	}

	// The request stream sends the navigation entry first and then the resources of the document.
	if !(implementation{}).SetDocumentStreamOn(document, "requests", true) {
		t.Fatal("the request stream did not turn on")
	}
	streams.wait(t, `"type":"entries"`)
	for _, text := range streams.all {
		if strings.Contains(text, `"type":"entries"`) {
			if !strings.Contains(text, `{"url":"http://soksak.probe.localhost/streams.html","type":"navigation"`) {
				t.Errorf("the first entries %s do not begin with the navigation", text)
			}
			break
		}
	}
	streams.wait(t, "pixel.png")

	// A new document resets both streams.
	streams.all = nil
	if !(implementation{}).LoadDocument(document, "soksak://probe/second.html") {
		t.Fatal("the region refused soksak://probe/second.html")
	}
	states.wait(t, "the load of the second page", func(s regionState) bool { return s.Title == "second" && !s.Loading })
	streams.wait(t, `"seq":3`)
	if streams.holding(`{"stream":"elements","message":{"type":"reset"}}`) != 1 ||
		streams.holding(`{"stream":"requests","message":{"type":"reset"}}`) != 1 {
		t.Errorf("the new document did not reset both streams once: %q", streams.all)
	}
	if !(implementation{}).AckDocumentStream(document, 2) {
		t.Error("an acknowledgement of a snapshot from before the reset was refused")
	}
	if !(implementation{}).SetDocumentStreamOn(document, "elements", false) || !(implementation{}).SetDocumentStreamOn(document, "requests", false) {
		t.Error("the streams did not turn off")
	}
	implementation{}.CloseDocument(document)
	if (implementation{}).SetDocumentStreamOn(document, "elements", true) || (implementation{}).AckDocumentStream(document, 3) {
		t.Error("a closed region took a stream switch or an acknowledgement")
	}
}

// streamRecords returns the texts of the error records of the document streams since the record from.
func streamRecords(from int) []string {
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	var texts []string
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.record.error" && record.fields["where"] == "document stream" {
			texts = append(texts, fmt.Sprint(record.fields["text"]))
		}
	}
	return texts
}

// runInPage runs the body of an async function in the page of region and returns the text that it returns.
func runInPage(t *testing.T, region *documentRegion, body string) string {
	t.Helper()
	params, err := json.Marshal(map[string]any{"expression": "(async () => { " + body + " })()", "awaitPromise": true, "returnByValue": true})
	if err != nil {
		t.Fatal(err)
	}
	var evaluated struct {
		Result struct {
			Value string `json:"value"`
		} `json:"result"`
		ExceptionDetails any `json:"exceptionDetails"`
	}
	answer := callRegion(t, region, "Runtime.evaluate", string(params))
	if err := json.Unmarshal([]byte(answer), &evaluated); err != nil || evaluated.ExceptionDetails != nil {
		t.Fatalf("the page answered %s: %v", answer, err)
	}
	return evaluated.Result.Value
}

// binaryAnswer is the answer of a request of the binary path that a page reports.
type binaryAnswer struct {
	Status int     `json:"status"`
	Type   *string `json:"type"`
	Length *string `json:"length"`
	Body   string  `json:"body"`
}

// requestBinary requests address with the fetch options of the page of region and returns the answer.
func requestBinary(t *testing.T, region *documentRegion, address, options string) binaryAnswer {
	t.Helper()
	text := runInPage(t, region, "const response = await fetch("+jsonString(address)+", "+options+"); return JSON.stringify({ status: response.status, "+
		"type: response.headers.get('content-type'), length: response.headers.get('content-length'), body: await response.text() });")
	var answer binaryAnswer
	if err := json.Unmarshal([]byte(text), &answer); err != nil {
		t.Fatalf("the page reported %s: %v", text, err)
	}
	return answer
}

// errorRecorded tells whether an error record of the document view holds text since the record from.
func errorRecorded(from int, text string) bool {
	for _, recorded := range notFoundRecords(from) {
		if recorded == text {
			return true
		}
	}
	return false
}

// contract: platform.windows.document-region.binary-store
func TestARegionKeepsTheBinaryStoreOfItsPlugin(t *testing.T) {
	captureNativeRecords()
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	region := documentRegionOf(document)
	if !(implementation{}).LoadDocument(document, "soksak://probe/second.html") {
		t.Fatal("the region refused soksak://probe/second.html")
	}
	states.wait(t, "the load of the plugin page", func(s regionState) bool { return s.Title == "second" && !s.Loading })
	identifier := regexp.MustCompile(`^[0-9a-f]{32}$`)

	// A put mints an id, and a take returns its bytes and releases it.
	id, err := implementation{}.PutDocumentBinary(document, []byte{1, 2, 3}, "application/octet-stream")
	if err != nil || !identifier.MatchString(id) {
		t.Fatalf("the put minted %q: %v", id, err)
	}
	if bytes, err := (implementation{}).TakeDocumentBinary(document, id); err != nil || string(bytes) != "\x01\x02\x03" {
		t.Errorf("the take returned %v: %v", bytes, err)
	}
	if _, err := (implementation{}).TakeDocumentBinary(document, id); err == nil || err.Error() != "the binary id is not stored" {
		t.Errorf("a second take of the id failed with %v", err)
	}

	// The page downloads the bytes of a put once, with their content type and length.
	nativeRecords.Lock()
	from := len(nativeRecords.all)
	nativeRecords.Unlock()
	id, err = implementation{}.PutDocumentBinary(document, []byte("abc"), "text/plain")
	if err != nil {
		t.Fatal(err)
	}
	local := "http://soksak.probe.localhost"
	if answer := requestBinary(t, region, "/.binary/"+id, "{}"); answer.Status != 200 || answer.Body != "abc" || answer.Type == nil ||
		*answer.Type != "text/plain" || answer.Length == nil || *answer.Length != "3" {
		t.Errorf("the download of a put answered %+v", answer)
	}
	refused := func(answer binaryAnswer, status int, reason string) {
		t.Helper()
		var body struct{ Error string }
		if answer.Status != status || answer.Type == nil || *answer.Type != "application/json" ||
			json.Unmarshal([]byte(answer.Body), &body) != nil || body.Error != reason {
			t.Errorf("the request answered %+v, want %d with the error %q", answer, status, reason)
		}
		if !errorRecorded(from, reason) {
			t.Errorf("the region did not record %q", reason)
		}
	}
	refused(requestBinary(t, region, "/.binary/"+id, "{}"), 404, "binary id "+id+" is not stored")
	refused(requestBinary(t, region, "/.binary/"+id, "{ method: 'POST', body: new Uint8Array([1]) }"), 405,
		local+"/.binary/"+id+" does not take POST")
	refused(requestBinary(t, region, "/.binary", "{}"), 405, local+"/.binary does not take GET")

	// The page uploads bytes, receives their id and length, and downloads the same bytes once with the content type of the upload.
	for _, upload := range []struct {
		length   int
		headers  string
		download string
	}{{16777216, "headers: { 'Content-Type': 'image/png' }, ", "image/png"}, {3, "", "application/octet-stream"}} {
		text := runInPage(t, region, fmt.Sprintf("const bytes = new Uint8Array(%d); for (let index = 0; index < bytes.length; index++) "+
			"bytes[index] = (index * 7) %% 251; const upload = await fetch('/.binary', { method: 'POST', %sbody: bytes }); "+
			"const answer = await upload.json(); const download = await fetch('/.binary/' + answer.id); "+
			"const back = new Uint8Array(await download.arrayBuffer()); "+
			"const same = back.length === bytes.length && back.every((value, index) => value === bytes[index]); "+
			"return JSON.stringify({ status: upload.status, id: answer.id ?? '', length: answer.length ?? -1, download: download.status, "+
			"type: download.headers.get('content-type'), same });", upload.length, upload.headers))
		var answer struct {
			Status, Length, Download int
			ID                       string
			Type                     string
			Same                     bool
		}
		if err := json.Unmarshal([]byte(text), &answer); err != nil || answer.Status != 200 || !identifier.MatchString(answer.ID) ||
			answer.Length != upload.length || answer.Download != 200 || answer.Type != upload.download || !answer.Same {
			t.Errorf("the upload of %d bytes answered %s (%v)", upload.length, text, err)
		}
	}
	refused(requestBinary(t, region, "/.binary", "{ method: 'POST', body: new Uint8Array(0) }"), 400, "the upload holds no bytes")
	refused(requestBinary(t, region, "/.binary", "{ method: 'POST', body: new Uint8Array(16777217) }"), 413,
		"the upload is over the limit of 16777216 bytes")

	// The store holds 64 MiB: four puts of 16 MiB fill it, and a further byte is refused.
	large := make([]byte, 16777217)
	var ids []string
	for range 4 {
		id, err := implementation{}.PutDocumentBinary(document, large[:16777216], "application/octet-stream")
		if err != nil {
			t.Fatalf("a put of 16 MiB was refused: %v", err)
		}
		ids = append(ids, id)
	}
	full := "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes"
	if _, err := (implementation{}).PutDocumentBinary(document, []byte{1}, "application/octet-stream"); err == nil || err.Error() != full {
		t.Errorf("a put into the full store was refused with %v, want %q", err, full)
	}
	for _, id := range ids {
		if _, err := (implementation{}).TakeDocumentBinary(document, id); err != nil {
			t.Fatal(err)
		}
	}
	for _, put := range []struct {
		bytes   []byte
		kind    string
		refusal string
	}{
		{nil, "application/octet-stream", "the put holds no bytes"},
		{large, "application/octet-stream", "the put is over the limit of 16777216 bytes"},
		{[]byte{1}, "text/plain\r\nX-Other: 1", "the content type of the put is not a header value"},
	} {
		if _, err := (implementation{}).PutDocumentBinary(document, put.bytes, put.kind); err == nil || err.Error() != put.refusal {
			t.Errorf("the put was refused with %v, want %q", err, put.refusal)
		}
	}

	// A request of the binary path of another plugin is refused.
	foreign := "http://soksak.other.localhost/.binary/00000000000000000000000000000000"
	runInPage(t, region, "new Image().src = "+jsonString(foreign)+"; return '';")
	t.Log("waiting for the refusal of the binary path of another plugin")
	runRegionMessages(func() bool { return errorRecorded(from, foreign+" is not a binary path of plugin probe") })

	// The binary path refuses each request of a page of another origin, and a load of the main document at the path, and keeps the id.
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-second.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the load of a file page", func(s regionState) bool { return strings.HasPrefix(s.URL, "file:") && !s.Loading })
	id, err = implementation{}.PutDocumentBinary(document, []byte("web"), "text/plain")
	if err != nil {
		t.Fatal(err)
	}
	address := local + "/.binary/" + id
	if answer := runInPage(t, region, "try { await fetch("+jsonString(address)+"); return 'answered'; } catch (error) { return 'network error'; }"); answer != "network error" {
		t.Errorf("the page of another origin read the download: %s", answer)
	}
	if reason := address + " is sent by null, not by a document of plugin probe"; !errorRecorded(from, reason) {
		t.Errorf("the region did not record %q", reason)
	}
	if !(implementation{}).LoadDocument(document, "soksak://probe/.binary/"+id) {
		t.Fatal("the region refused the binary path as an address")
	}
	reason := address + " is a load of the main document, not a request of a document of plugin probe"
	t.Log("waiting for the refusal of the load of the main document at the binary path")
	runRegionMessages(func() bool { return errorRecorded(from, reason) })
	if bytes, err := (implementation{}).TakeDocumentBinary(document, id); err != nil || string(bytes) != "web" {
		t.Errorf("the refused requests did not keep the id: %q, %v", bytes, err)
	}

	implementation{}.CloseDocument(document)
	if _, err := (implementation{}).TakeDocumentBinary(document, id); err == nil || err.Error() != "the document region is closed" {
		t.Errorf("a take of a closed region failed with %v", err)
	}
	if _, err := (implementation{}).PutDocumentBinary(document, []byte{1}, "text/plain"); err == nil || err.Error() != "the document region is closed" {
		t.Errorf("a put of a closed region failed with %v", err)
	}
}

// contract: platform.windows.document-region.restores-only-an-empty-state
func TestARegionRestoresOnlyAnEmptyInteractionState(t *testing.T) {
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, _ := openPluginRegion(t, surface, directory, "")
	if err := (implementation{}).RestoreDocument(document, ""); err != nil {
		t.Errorf("the restore of the empty interaction state failed with %v", err)
	}
	refusal := "a document region on Windows restores no interactionState, because WebView2 restores no session history"
	if err := (implementation{}).RestoreDocument(document, "AAAA"); err == nil || err.Error() != refusal {
		t.Errorf("the restore of a stored interaction state failed with %v, want %q", err, refusal)
	}
	implementation{}.CloseDocument(document)
	if err := (implementation{}).RestoreDocument(document, ""); err == nil || err.Error() != "the document region is closed" {
		t.Errorf("the restore of a closed region failed with %v", err)
	}
}

// contract: platform.windows.document-region.view-channel
func TestAViewSendsItsMessagesItsResponsivenessAndItsEnd(t *testing.T) {
	captureNativeRecords()
	// A view page holds the view import map, which the host sets before it opens a view.
	coreRoot.Lock()
	saved := coreRoot.importMap
	coreRoot.Unlock()
	t.Cleanup(func() {
		coreRoot.Lock()
		coreRoot.importMap = saved
		coreRoot.Unlock()
	})
	if err := (implementation{}).SetViewImportMap(`{"imports":{}}`); err != nil {
		t.Fatal(err)
	}
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	channel := `window.webkit.messageHandlers["sok-view"].postMessage({ event: "view.ready", top: window.top === window });`
	document, states := openPluginRegion(t, surface, directory, channel)
	region := documentRegionOf(document)
	messages, notices := &regionTexts{}, &regionTexts{}
	ended := 0
	if err := (implementation{}).SetViewMessage(document, messages.receive); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetViewEnded(document, func() { ended++ }); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetViewResponsiveness(document, func(responsive bool) { notices.receive(fmt.Sprint(responsive)) }); err != nil {
		t.Fatal(err)
	}
	// Chromium checks the responsiveness of a page that shows.
	implementation{}.PlaceDocument(document, 0, 0, 0, 0, true)
	if !(implementation{}).LoadDocument(document, "soksak://probe/second.html") {
		t.Fatal("the region refused soksak://probe/second.html")
	}
	states.wait(t, "the load of the view page", func(s regionState) bool { return s.Title == "second" && !s.Loading })

	// The channel script posts through sok-view in the page world of the main frame, and so does the page.
	messages.wait(t, `{"message":{"event":"view.ready","top":true}}`)
	runInPage(t, region, `window.webkit.messageHandlers["sok-view"].postMessage([1, "two", null]); return "";`)
	messages.wait(t, `{"message":[1,"two",null]}`)
	if count := messages.holding("view.ready"); count != 1 {
		t.Errorf("the view received %d ready messages, want the one of the main frame: %q", count, messages.all)
	}

	// A page that runs without a pause past the hang check of WebView2 while a press waits is unresponsive, and responsive again
	// when it handles its work.
	runInPage(t, region, `setTimeout(() => { const end = Date.now() + 45000; while (Date.now() < end) {} }, 0); return "";`)
	for _, kind := range []string{"mousePressed", "mouseReleased"} {
		params := fmt.Sprintf(`{"type":%q,"x":20,"y":20,"button":"left","buttons":1,"clickCount":1}`, kind)
		if err := region.devTools("Input.dispatchMouseEvent", params, nil); err != nil {
			t.Fatal(err)
		}
	}
	notices.wait(t, "false")
	notices.wait(t, "true")
	if len(notices.all) != 2 {
		t.Errorf("the view received the responsiveness notices %q, want false and then true", notices.all)
	}

	// The end of the process of the page ends the page and calls the end receiver once.
	from := len(nativeRecords.all)
	address := states.last.URL
	if err := region.devTools("Page.crash", "{}", nil); err != nil {
		t.Fatal(err)
	}
	t.Log("waiting for the end of the view")
	runRegionMessages(func() bool { return ended > 0 })
	if !errorRecorded(from, "web content process terminated: "+address) {
		t.Errorf("the end of the process of %s was not recorded", address)
	}
	if states.last.Error == nil || *states.last.Error != "the web content process ended" {
		t.Errorf("the state after the end holds the error %v", states.last.Error)
	}
	implementation{}.CloseDocument(document)
	for name, set := range map[string]func() error{
		"the view message receiver":        func() error { return (implementation{}).SetViewMessage(document, messages.receive) },
		"the view end receiver":            func() error { return (implementation{}).SetViewEnded(document, func() {}) },
		"the view responsiveness receiver": func() error { return (implementation{}).SetViewResponsiveness(document, func(bool) {}) },
	} {
		if err := set(); err == nil || err.Error() != name+" names no document region" {
			t.Errorf("%s of a closed region was set with %v", name, err)
		}
	}
	if ended != 1 {
		t.Errorf("the end receiver was called %d times, want once", ended)
	}
}

// contract: platform.windows.document-region.document-scripts
func TestADocumentScriptRunsAtTheStartOfEachMainFrameDocument(t *testing.T) {
	surface := testRegionHost(t)
	directory := regionDirectory(t)
	endRegionEnvironment(t, directory)
	document, states := openPluginRegion(t, surface, directory, "")
	region := documentRegionOf(document)
	// A script that the host adds before the controller comes runs in the first document.
	if err := (implementation{}).AddDocumentScript(document, `(window.sokProbe ??= []).push("first");`); err != nil {
		t.Fatal(err)
	}
	loaded := func(address, what string) string {
		t.Helper()
		if !(implementation{}).LoadDocument(document, address) {
			t.Fatalf("the region refused %s", address)
		}
		return states.wait(t, what, func(s regionState) bool {
			return s.URL == webAddress(address) && strings.HasPrefix(s.Title, "{") && !s.Loading
		}).Title
	}
	if got, want := loaded("soksak://probe/scripts.html", "the first load of the page of scripts"), `{"page":["first"],"frame":null}`; got != want {
		t.Errorf("the first document reported %s, want %s", got, want)
	}

	// A script added after a load runs from the next document, after the script added before it.
	if err := (implementation{}).AddDocumentScript(document, `(window.sokProbe ??= []).push("second");`); err != nil {
		t.Fatal(err)
	}
	if got := runInPage(t, region, `return JSON.stringify(window.sokProbe);`); got != `["first"]` {
		t.Errorf("the loaded document holds %s after the second script was added, want [\"first\"]", got)
	}
	if got, want := loaded("soksak://probe/scripts.html?again", "the second load of the page of scripts"), `{"page":["first","second"],"frame":null}`; got != want {
		t.Errorf("the second document reported %s, want %s", got, want)
	}

	for source, refusal := range map[string]string{
		"window.a = 1;\x00":  "the document script holds a NUL character",
		"window.a = '\xff';": "the document script is not UTF-8",
	} {
		if err := (implementation{}).AddDocumentScript(document, source); err == nil || err.Error() != refusal {
			t.Errorf("the document script %q was added with %v, want %q", source, err, refusal)
		}
	}
	implementation{}.CloseDocument(document)
	if err := (implementation{}).AddDocumentScript(document, "window.a = 1;"); err == nil || err.Error() != "the document script names no document region" {
		t.Errorf("the document script of a closed region was added with %v", err)
	}
}
