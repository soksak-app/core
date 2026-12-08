//go:build windows

package windows

// The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4), and the addresses of the web views of
// the regions and the views (docs/spec/native-host.md#application-addresses). The application sets the core root and the map at its
// start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
// into the page of a view; the platform stores both for the resource
// request handler of the WebView2 of a view.
//
// WebView2 refuses a cross-origin request of a scheme other than http and https, so a web view takes each address
// soksak://<owner>/<path> that the host names at http://soksak.<owner>.localhost/<path>, which keeps one origin for each owner on a
// loopback name.

import (
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"unicode/utf8"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/wailsapp/go-webview2/webviewloader"
	sys "golang.org/x/sys/windows"
)

// coreRoot is the resolver of the core root and the view import map. The application sets them at its start, and they stay for
// the process.
var coreRoot struct {
	sync.Mutex
	resolve   platform.CoreRootResolver
	importMap *string
}

// SetCoreRoot registers the resolver of the core root; a second registration is refused.
func (implementation) SetCoreRoot(resolve platform.CoreRootResolver) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if coreRoot.resolve != nil {
		return errors.New("the core root resolver is already set")
	}
	coreRoot.resolve = resolve
	return nil
}

// SetViewImportMap sets the view import map that the page of each view receives, with each specifier at the address that a web view
// takes for it.
func (implementation) SetViewImportMap(text string) error {
	var read struct {
		Imports map[string]string `json:"imports"`
	}
	if err := json.Unmarshal([]byte(text), &read); err != nil || read.Imports == nil {
		return errors.New("the view import map is not a JSON object of string imports")
	}
	for specifier, address := range read.Imports {
		read.Imports[specifier] = webAddress(address)
	}
	given, err := json.Marshal(read)
	if err != nil {
		return err
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	kept := string(given)
	coreRoot.importMap = &kept
	return nil
}

// The scheme of the addresses that the host names, and the parts of the address at which a web view takes them.
const (
	soksakScheme    = "soksak://"
	localHostScheme = "http://"
	localHostStart  = "soksak."
	localHostEnd    = ".localhost"
)

// webAddress returns the address that a web view takes for address: http://soksak.<owner>.localhost/<path> for
// soksak://<owner>/<path>, with its path, its query and its fragment unchanged, and every other address unchanged.
func webAddress(address string) string {
	rest, found := strings.CutPrefix(address, soksakScheme)
	if !found {
		return address
	}
	end := strings.IndexAny(rest, "/?#")
	if end < 0 {
		end = len(rest)
	}
	owner, tail := rest[:end], rest[end:]
	if !strings.HasPrefix(tail, "/") {
		tail = "/" + tail
	}
	return localHostScheme + localHostStart + owner + localHostEnd + tail
}

// ownerOfRequest returns the owner and the path of a request of a web view at http://soksak.<owner>.localhost/<path>, without its
// query and its fragment. A request of another scheme or another host names no owner and returns two empty texts.
func ownerOfRequest(address string) (owner, path string) {
	rest, found := strings.CutPrefix(address, localHostScheme)
	if !found {
		return "", ""
	}
	end := strings.IndexAny(rest, "/?#")
	if end < 0 {
		end = len(rest)
	}
	host, tail := rest[:end], rest[end:]
	name, found := strings.CutPrefix(host, localHostStart)
	if !found {
		return "", ""
	}
	if name, found = strings.CutSuffix(name, localHostEnd); !found || name == "" {
		return "", ""
	}
	if cut := strings.IndexAny(tail, "?#"); cut >= 0 {
		tail = tail[:cut]
	}
	if tail == "" {
		tail = "/"
	}
	return name, tail
}

// The document regions and the views of Windows (docs/spec/native-surfaces.md#document-regions-on-windows): each is a WebView2 with
// windowed hosting whose parent window is its surface host, in the WebView2 environment of its data store directory.

// The vtable slots of the WebView2 interfaces that the regions call (WebView2.h).
const (
	// ICoreWebView2Environment.
	environmentCreateController = 3

	// ICoreWebView2Controller.
	controllerPutIsVisible  = 4
	controllerPutBounds     = 6
	controllerPutZoomFactor = 8
	controllerClose         = 24
	controllerGetCore       = 25

	// ICoreWebView2.
	webviewGetSource                        = 4
	webviewNavigate                         = 5
	webviewAddNavigationStarting            = 7
	webviewAddSourceChanged                 = 11
	webviewAddHistoryChanged                = 13
	webviewReload                           = 31
	webviewGetCanGoBack                     = 38
	webviewGetCanGoForward                  = 39
	webviewGoBack                           = 40
	webviewGoForward                        = 41
	webviewGetDevToolsProtocolEventReceiver = 42
	webviewStop                             = 43
	webviewAddDocumentTitleChanged          = 46
	webviewGetDocumentTitle                 = 48

	// ICoreWebView2NavigationCompletedEventArgs.
	navigationArgsGetIsSuccess      = 3
	navigationArgsGetWebErrorStatus = 4

	// ICoreWebView2DevToolsProtocolEventReceiver and ICoreWebView2DevToolsProtocolEventReceivedEventArgs.
	devToolsReceiverAdd          = 3
	devToolsReceiverRemove       = 4
	devToolsArgsGetParameterJSON = 3
)

// webErrorStatusOperationCanceled is COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, the status of a navigation that a later one
// replaced, which is no failure of the region.
const webErrorStatusOperationCanceled = 14

// webErrorStatusNames names each COREWEBVIEW2_WEB_ERROR_STATUS by its value.
var webErrorStatusNames = []string{"unknown", "certificate common name is incorrect", "certificate expired",
	"client certificate contains errors", "certificate revoked", "certificate is invalid", "server unreachable", "timeout",
	"invalid server response", "connection aborted", "connection reset", "disconnected", "cannot connect", "host name not resolved",
	"operation canceled", "redirect failed", "unexpected error", "valid authentication credentials required",
	"valid proxy authentication required"}

// regionWorld is the name of the isolated world of the script of a region, and regionBinding the name of the binding through which
// that script reports the scroll position and the link under the pointer.
const (
	regionWorld   = "soksak-region"
	regionBinding = "soksakRegion"
)

// regionScript is the script of a region in its isolated world of each document of the main frame: it reports the scroll position of
// the document at each scroll event, which the document of a hidden region also receives, and the address of the link under the pointer at mouseover and mouseout.
const regionScript = `(() => {
  if (window.top !== window) return;
  const report = (value) => globalThis.` + regionBinding + `(JSON.stringify(value));
  addEventListener("scroll", () => report({ scroll: { x: window.scrollX, y: window.scrollY } }), { passive: true, capture: true });
  const linkOf = (target) => target instanceof Element ? target.closest("a[href]") : null;
  addEventListener("mouseover", (event) => {
    const link = linkOf(event.target);
    report({ link: link ? link.href : "" });
  }, true);
  addEventListener("mouseout", (event) => {
    if (!linkOf(event.relatedTarget)) report({ link: "" });
  }, true);
})();`

// regionEntry is one entry of the session history of a region.
type regionEntry struct {
	URL   string `json:"url"`
	Title string `json:"title"`
}

// regionHistory is the session history of a region: its entries from the oldest to the newest and the index of the current entry, -1
// before the first load. ids are the entry ids of the DevTools Protocol, in the order of the entries.
type regionHistory struct {
	Entries []regionEntry `json:"entries"`
	Index   int           `json:"index"`
	ids     []int
}

// regionScroll is the scroll position of the document of a region in CSS pixels.
type regionScroll struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
}

// regionState is the state that a region sends, the document-state of docs/spec/native-surfaces.md#document-regions.
type regionState struct {
	URL          string        `json:"url"`
	Title        string        `json:"title"`
	Loading      bool          `json:"loading"`
	Progress     float64       `json:"progress"`
	CanGoBack    bool          `json:"canGoBack"`
	CanGoForward bool          `json:"canGoForward"`
	Error        *string       `json:"error"`
	Scroll       regionScroll  `json:"scroll"`
	History      regionHistory `json:"history"`
	Link         string        `json:"link"`
	Navigations  int           `json:"navigations"`
}

// regionFrame is the placement of a region: the insets of its surface in CSS pixels, whether it shows, and whether the host placed it.
type regionFrame struct {
	left, top, right, bottom float64
	visible, placed          bool
}

// documentRegion is a document region or a view. Its fields belong to the UI thread.
type documentRegion struct {
	host    uintptr
	options platform.DocumentOptions
	// environment is the ICoreWebView2Environment of the region, which creates the responses to its requests; the environments of the
	// data store directories hold it for the process.
	environment uintptr
	// viewPage is the decoded path of the last load of a view, the page that receives the view import map.
	viewPage string
	changed  func(string)
	// controller and core are the ICoreWebView2Controller and the ICoreWebView2 of the region, 0 until WebView2 created them.
	controller, core uintptr
	// closed tells that the region was closed; a controller that comes after the close is closed at once. ready tells that the script
	// of the region was added, after which the region navigates.
	closed, ready bool
	// The placement, the address, the zoom and the appearance that the host set, which the controller takes when it comes.
	frame   regionFrame
	address string
	zoom    float64
	dark    *bool
	// state is the state that the region sends.
	state regionState
	// events holds the token of each event subscription of the web view by its remove slot, and handlers the handlers, which the close
	// releases; receiver is the DevTools event receiver of Runtime.bindingCalled and receiverToken its subscription.
	events        map[int]int64
	handlers      []uintptr
	receiver      uintptr
	receiverToken int64
}

// documentRegions holds each region that exists, by its handle.
var documentRegions = struct {
	sync.Mutex
	of map[unsafe.Pointer]*documentRegion
}{of: map[unsafe.Pointer]*documentRegion{}}

// documentRegionOf returns the region of document, or nil for a handle that names no region, such as a closed one.
func documentRegionOf(document unsafe.Pointer) *documentRegion {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	return documentRegions.of[document]
}

// reportRegion writes the failure of an operation of a region without an error result to the application log.
func reportRegion(err error) {
	logError("document region", err.Error())
}

// regionEnvironment is the WebView2 environment of one data store directory: environment is the ICoreWebView2Environment, 0 while its
// creation runs, err the failure of the creation, and waiting the regions that wait for it. regionEnvironments holds them by directory
// for the process, and the UI thread alone reads and writes them.
type regionEnvironment struct {
	environment uintptr
	err         error
	waiting     []func(environment uintptr, err error)
}

var regionEnvironments = map[string]*regionEnvironment{}

// environmentCompletion receives the environment of one data store directory.
type environmentCompletion struct{ directory string }

// EnvironmentCompleted keeps the environment of the directory and gives it to the regions that wait for it. It runs on the UI thread.
func (c environmentCompletion) EnvironmentCompleted(result webviewloader.HRESULT, created *webviewloader.ICoreWebView2Environment) webviewloader.HRESULT {
	entry := regionEnvironments[c.directory]
	if result < 0 || created == nil {
		entry.err = fmt.Errorf("the WebView2 environment of %s was not created: HRESULT %#08x", c.directory, uint32(result))
	} else {
		created.AddRef()
		entry.environment = uintptr(unsafe.Pointer(created))
	}
	waiting := entry.waiting
	entry.waiting = nil
	for _, wait := range waiting {
		wait(entry.environment, entry.err)
	}
	return 0
}

// withEnvironment runs ready with the environment of directory, at once when it exists and otherwise when its creation ends. It runs on
// the UI thread.
func withEnvironment(directory string, ready func(environment uintptr, err error)) error {
	if entry := regionEnvironments[directory]; entry != nil {
		if entry.environment != 0 || entry.err != nil {
			ready(entry.environment, entry.err)
			return nil
		}
		entry.waiting = append(entry.waiting, ready)
		return nil
	}
	// WebView2 runs in the single-threaded apartment of the UI thread, as a framework initializes COM on it; a thread that holds that
	// apartment already answers S_FALSE, which CoInitializeEx returns without an error.
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		return fmt.Errorf("the COM apartment of the UI thread: %w", err)
	}
	entry := &regionEnvironment{waiting: []func(uintptr, error){ready}}
	regionEnvironments[directory] = entry
	if err := webviewloader.CreateCoreWebView2EnvironmentWithOptions(environmentCompletion{directory: directory},
		webviewloader.WithUserDataFolder(directory)); err != nil {
		delete(regionEnvironments, directory)
		return fmt.Errorf("the WebView2 environment of %s: %w", directory, err)
	}
	return nil
}

// CreateDocument creates a hidden document region in the surface host, or a view when the options carry a view channel. The handle
// is valid at once; the controller of WebView2 comes in a later turn of the message loop and takes the operations of the host that
// came before it.
func (implementation) CreateDocument(surface unsafe.Pointer, options platform.DocumentOptions, changed func(state string)) (unsafe.Pointer, error) {
	refused := func(cause error) (unsafe.Pointer, error) {
		return nil, fmt.Errorf("cannot create a document view in this surface: %w", cause)
	}
	for _, text := range []struct{ what, value string }{
		{"the data store directory", options.Directory},
		{"the plugin folder", options.Folder},
		{"the plugin id", options.Plugin},
		{"the process label", options.Label},
		{"the view channel", options.Channel},
	} {
		if strings.ContainsRune(text.value, 0) {
			return refused(fmt.Errorf("%s contains NUL", text.what))
		}
	}
	host, err := surfaceOf(surface, "the document region")
	if err != nil {
		return refused(err)
	}
	if !filepath.IsAbs(options.Directory) {
		return refused(fmt.Errorf("the data store directory %q is not absolute", options.Directory))
	}
	if err := (implementation{}).CreatePrivateDirectories(options.Directory); err != nil {
		return refused(fmt.Errorf("the data store directory %s: %w", options.Directory, err))
	}
	region := &documentRegion{host: host.window, options: options, changed: changed, zoom: 1, events: map[int]int64{}}
	region.state.History = regionHistory{Entries: []regionEntry{}, Index: -1}
	document := unsafe.Pointer(region)
	documentRegions.Lock()
	documentRegions.of[document] = region
	documentRegions.Unlock()
	if err := withEnvironment(options.Directory, region.environmentReady); err != nil {
		documentRegions.Lock()
		delete(documentRegions.of, document)
		documentRegions.Unlock()
		return refused(err)
	}
	return document, nil
}

// environmentReady asks the environment for the controller of the region in its host. It runs on the UI thread.
func (r *documentRegion) environmentReady(environment uintptr, err error) {
	if r.closed {
		return
	}
	if err != nil {
		r.failed(err)
		return
	}
	r.environment = environment
	handler := newHandler(handlerVtables().valued, r.controllerReady)
	defer comCall(handler, slotRelease)
	if result := comCall(environment, environmentCreateController, r.host, handler); failedResult(result) {
		r.failed(resultError("CreateCoreWebView2Controller", result))
	}
}

// failed records a creation that WebView2 refused in the application log and in the state of the region.
func (r *documentRegion) failed(err error) {
	reportRegion(err)
	text := err.Error()
	r.state.Error = &text
	r.send()
}

// controllerReady takes the new controller of the region and applies the operations that the host made before it, in the order of the
// specification. It runs on the UI thread.
func (r *documentRegion) controllerReady(result, controller uintptr) {
	if failedResult(result) || controller == 0 {
		if !r.closed {
			r.failed(resultError("the controller of the document region was not created", result))
		}
		return
	}
	if r.closed {
		comCall(controller, controllerClose)
		return
	}
	comCall(controller, slotAddRef)
	r.controller = controller
	if result := comCall(controller, controllerGetCore, uintptr(unsafe.Pointer(&r.core))); failedResult(result) || r.core == 0 {
		r.core = 0
		r.failed(resultError("get_CoreWebView2", result))
		return
	}
	if err := r.watch(); err != nil {
		r.failed(err)
		return
	}
	r.place()
	if r.zoom != 1 {
		r.applyZoom()
	}
	if r.dark != nil {
		r.applyAppearance()
	}
}

// scriptAdded navigates the region to the address that the host set before its script was added.
func (r *documentRegion) scriptAdded() {
	r.ready = true
	if r.address != "" {
		r.navigate()
	}
}

// subscribe adds a handler that runs invoke with the arguments of the event of the web view at the add slot, whose remove slot is the
// next slot.
func (r *documentRegion) subscribe(name string, add int, invoke func(args uintptr)) error {
	handler := newHandler(handlerVtables().valued, func(_, args uintptr) { invoke(args) })
	var token int64
	if result := comCall(r.core, add, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError(name, result)
	}
	r.events[add+1] = token
	r.handlers = append(r.handlers, handler)
	return nil
}

// watch subscribes to the events of the web view that change the state of the region, and adds the script of the region in its
// isolated world with the binding through which it reports.
func (r *documentRegion) watch() error {
	for _, event := range []struct {
		name   string
		add    int
		invoke func(args uintptr)
	}{
		{"add_NavigationStarting", webviewAddNavigationStarting, func(uintptr) { r.navigationStarted() }},
		{"add_SourceChanged", webviewAddSourceChanged, func(uintptr) { r.sourceChanged() }},
		{"add_DocumentTitleChanged", webviewAddDocumentTitleChanged, func(uintptr) { r.titleChanged() }},
		{"add_HistoryChanged", webviewAddHistoryChanged, func(uintptr) { r.historyChanged() }},
		{"add_NavigationCompleted", webviewAddNavigationCompleted, r.navigationCompleted},
	} {
		if err := r.subscribe(event.name, event.add, event.invoke); err != nil {
			return err
		}
	}
	if err := r.answerRequests(); err != nil {
		return err
	}
	name, err := sys.UTF16PtrFromString("Runtime.bindingCalled")
	if err != nil {
		return err
	}
	if result := comCall(r.core, webviewGetDevToolsProtocolEventReceiver, uintptr(unsafe.Pointer(name)), uintptr(unsafe.Pointer(&r.receiver))); failedResult(result) {
		return resultError("GetDevToolsProtocolEventReceiver", result)
	}
	handler := newHandler(handlerVtables().valued, func(_, args uintptr) { r.bindingCalled(args) })
	if result := comCall(r.receiver, devToolsReceiverAdd, handler, uintptr(unsafe.Pointer(&r.receiverToken))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError("add_DevToolsProtocolEventReceived", result)
	}
	r.handlers = append(r.handlers, handler)
	script, err := json.Marshal(map[string]string{"source": regionScript, "worldName": regionWorld})
	if err != nil {
		return err
	}
	binding, err := json.Marshal(map[string]string{"name": regionBinding, "executionContextName": regionWorld})
	if err != nil {
		return err
	}
	// The DevTools Protocol answers the calls of a web view in their order, so the answer of the script is the last: the region
	// navigates after it, and the script runs in the first document. The isolated world of the script exists only while the Page domain
	// is enabled, and Runtime.bindingCalled comes only while the Runtime domain is enabled; on Windows the binding was never called
	// without Page.enable.
	for _, call := range []struct {
		method, params string
		answered       func(string)
	}{
		{"Page.enable", "{}", nil},
		{"Runtime.enable", "{}", nil},
		{"Runtime.addBinding", string(binding), nil},
		{"Page.addScriptToEvaluateOnNewDocument", string(script), func(string) { r.scriptAdded() }},
	} {
		if err := r.devTools(call.method, call.params, call.answered); err != nil {
			return err
		}
	}
	return nil
}

// devTools calls method of the DevTools Protocol of the web view with params, and gives the JSON answer to answered when it is not
// nil and the region is open; a refusal that comes later is written to the application log.
func (r *documentRegion) devTools(method, params string, answered func(answer string)) error {
	methodText, err := sys.UTF16PtrFromString(method)
	if err != nil {
		return err
	}
	paramsText, err := sys.UTF16PtrFromString(params)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, func(result, answer uintptr) {
		if failedResult(result) {
			reportRegion(resultError(method, result))
			return
		}
		if answered != nil && !r.closed {
			answered(sys.UTF16ToString(wideAt(answer)))
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(r.core, webviewCallDevToolsProtocolMethod, uintptr(unsafe.Pointer(methodText)), uintptr(unsafe.Pointer(paramsText)), handler); failedResult(result) {
		return resultError(method, result)
	}
	return nil
}

// send gives the state of the region to the host.
func (r *documentRegion) send() {
	text, err := json.Marshal(r.state)
	if err != nil {
		reportRegion(fmt.Errorf("the state is not JSON: %w", err))
		return
	}
	r.changed(string(text))
}

// readText reads a text property of the web view at slot, which WebView2 allocates and this function frees.
func (r *documentRegion) readText(name string, slot int) (string, error) {
	var text uintptr
	if result := comCall(r.core, slot, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return "", resultError(name, result)
	}
	value := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	return value, nil
}

// navigationStarted counts a navigation that starts and marks the region loading.
func (r *documentRegion) navigationStarted() {
	r.state.Navigations++
	r.state.Loading, r.state.Progress, r.state.Error = true, 0, nil
	r.send()
}

// sourceChanged reads the address of the document.
func (r *documentRegion) sourceChanged() {
	source, err := r.readText("get_Source", webviewGetSource)
	if err != nil {
		reportRegion(err)
		return
	}
	r.state.URL = source
	r.send()
}

// titleChanged reads the title of the document.
func (r *documentRegion) titleChanged() {
	title, err := r.readText("get_DocumentTitle", webviewGetDocumentTitle)
	if err != nil {
		reportRegion(err)
		return
	}
	r.state.Title = title
	r.send()
}

// historyChanged reads whether the web view can go back and forward, and reads its session history through the DevTools Protocol.
func (r *documentRegion) historyChanged() {
	var back, forward int32
	if result := comCall(r.core, webviewGetCanGoBack, uintptr(unsafe.Pointer(&back))); failedResult(result) {
		reportRegion(resultError("get_CanGoBack", result))
		return
	}
	if result := comCall(r.core, webviewGetCanGoForward, uintptr(unsafe.Pointer(&forward))); failedResult(result) {
		reportRegion(resultError("get_CanGoForward", result))
		return
	}
	r.state.CanGoBack, r.state.CanGoForward = back != 0, forward != 0
	r.send()
	if err := r.devTools("Page.getNavigationHistory", "{}", r.historyRead); err != nil {
		reportRegion(err)
	}
}

// historyRead keeps the session history of an answer of Page.getNavigationHistory and sends it.
func (r *documentRegion) historyRead(answer string) {
	var read struct {
		CurrentIndex int `json:"currentIndex"`
		Entries      []struct {
			ID    int    `json:"id"`
			URL   string `json:"url"`
			Title string `json:"title"`
		} `json:"entries"`
	}
	if err := json.Unmarshal([]byte(answer), &read); err != nil {
		reportRegion(fmt.Errorf("Page.getNavigationHistory answered no history: %w", err))
		return
	}
	history := regionHistory{Entries: []regionEntry{}, Index: read.CurrentIndex}
	for _, entry := range read.Entries {
		history.Entries = append(history.Entries, regionEntry{URL: entry.URL, Title: entry.Title})
		history.ids = append(history.ids, entry.ID)
	}
	r.state.History = history
	r.send()
}

// navigationCompleted ends the load and records the web error status of a navigation that failed.
func (r *documentRegion) navigationCompleted(args uintptr) {
	r.state.Loading, r.state.Progress = false, 1
	var success int32
	if result := comCall(args, navigationArgsGetIsSuccess, uintptr(unsafe.Pointer(&success))); failedResult(result) {
		reportRegion(resultError("get_IsSuccess", result))
	} else if success == 0 {
		var status int32
		if result := comCall(args, navigationArgsGetWebErrorStatus, uintptr(unsafe.Pointer(&status))); failedResult(result) {
			reportRegion(resultError("get_WebErrorStatus", result))
		} else if status != webErrorStatusOperationCanceled {
			text := fmt.Sprintf("web error status %d", status)
			if status >= 0 && int(status) < len(webErrorStatusNames) {
				text = webErrorStatusNames[status]
			}
			r.state.Error = &text
		}
	}
	r.send()
}

// bindingCalled takes a report of the script of the region, {scroll: {x, y}} or {link}.
func (r *documentRegion) bindingCalled(args uintptr) {
	var text uintptr
	if result := comCall(args, devToolsArgsGetParameterJSON, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		reportRegion(resultError("get_ParameterObjectAsJson", result))
		return
	}
	parameters := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	var call struct {
		Name    string `json:"name"`
		Payload string `json:"payload"`
	}
	if err := json.Unmarshal([]byte(parameters), &call); err != nil {
		reportRegion(fmt.Errorf("Runtime.bindingCalled is not JSON: %w", err))
		return
	}
	// silent: a binding of another name belongs to another script of the web view, which receives it itself.
	if call.Name != regionBinding {
		return
	}
	var report struct {
		Scroll *regionScroll `json:"scroll"`
		Link   *string       `json:"link"`
	}
	if err := json.Unmarshal([]byte(call.Payload), &report); err != nil {
		reportRegion(fmt.Errorf("the report of the region script is not JSON: %w", err))
		return
	}
	if report.Scroll != nil {
		r.state.Scroll = *report.Scroll
	}
	if report.Link != nil {
		r.state.Link = *report.Link
	}
	r.send()
}

// LoadDocument opens an http, https, file or soksak address; it returns false for another address and for a closed region.
func (implementation) LoadDocument(document unsafe.Pointer, address string) bool {
	region := documentRegionOf(document)
	if region == nil || strings.ContainsRune(address, 0) {
		return false
	}
	scheme, _, found := strings.Cut(address, ":")
	if !found {
		return false
	}
	switch strings.ToLower(scheme) {
	case "http", "https", "file", "soksak":
	default:
		return false
	}
	region.address = webAddress(address)
	if region.options.Channel != "" {
		_, path := ownerOfRequest(region.address)
		region.viewPage = decodedPath(path)
	}
	if region.ready {
		region.navigate()
	}
	return true
}

// navigate navigates the web view to the address of the region.
func (r *documentRegion) navigate() {
	text, err := sys.UTF16PtrFromString(r.address)
	if err != nil {
		reportRegion(err)
		return
	}
	if result := comCall(r.core, webviewNavigate, uintptr(unsafe.Pointer(text))); failedResult(result) {
		reportRegion(resultError("Navigate "+r.address, result))
	}
}

// ZoomDocument sets the page zoom of the document. It returns false when the value is not a finite positive number and for a closed
// region.
func (implementation) ZoomDocument(document unsafe.Pointer, zoom float64) bool {
	region := documentRegionOf(document)
	if region == nil || math.IsNaN(zoom) || math.IsInf(zoom, 0) || zoom <= 0 {
		return false
	}
	region.zoom = zoom
	if region.controller != 0 {
		region.applyZoom()
	}
	return true
}

// applyZoom sets the zoom factor of the controller.
func (r *documentRegion) applyZoom() {
	// A double goes in the floating point register of its place: the system call of amd64 copies each argument into both kinds of
	// register, and the system call of arm64 passes no floating point register.
	if runtime.GOARCH != "amd64" {
		reportRegion(fmt.Errorf("a double argument is not known on %s", runtime.GOARCH))
		return
	}
	if result := comCall(r.controller, controllerPutZoomFactor, uintptr(math.Float64bits(r.zoom))); failedResult(result) {
		reportRegion(resultError("put_ZoomFactor", result))
	}
}

// The actions of GoDocument.
const (
	goBack = iota
	goForward
	goReload
	goStop
	goEntry
)

// GoDocument runs back 0, forward 1, reload 2, stop 3 and the history entry 4 at offset, and returns whether it ran. A region whose
// controller has not come has no history and runs nothing.
func (implementation) GoDocument(document unsafe.Pointer, action, offset int) bool {
	region := documentRegionOf(document)
	if region == nil || region.core == 0 {
		return false
	}
	switch action {
	case goBack, goForward:
		slot, method := webviewGetCanGoBack, webviewGoBack
		if action == goForward {
			slot, method = webviewGetCanGoForward, webviewGoForward
		}
		var can int32
		if result := comCall(region.core, slot, uintptr(unsafe.Pointer(&can))); failedResult(result) || can == 0 {
			return false
		}
		return !failedResult(comCall(region.core, method))
	case goReload:
		return !failedResult(comCall(region.core, webviewReload))
	case goStop:
		return !failedResult(comCall(region.core, webviewStop))
	case goEntry:
		history := region.state.History
		target := history.Index + offset
		if offset == 0 || target < 0 || target >= len(history.ids) {
			return false
		}
		if err := region.devTools("Page.navigateToHistoryEntry", fmt.Sprintf(`{"entryId":%d}`, history.ids[target]), nil); err != nil {
			reportRegion(err)
			return false
		}
		return true
	}
	return false
}

// SetDocumentAppearance sets the preferred color scheme of the profile of the region, which its documents follow.
func (implementation) SetDocumentAppearance(document unsafe.Pointer, dark bool) {
	region := documentRegionOf(document)
	if region == nil {
		reportRegion(errors.New("the appearance names no document region"))
		return
	}
	region.dark = &dark
	if region.core != 0 {
		region.applyAppearance()
	}
}

// applyAppearance sets the preferred color scheme of the profile of the web view.
func (r *documentRegion) applyAppearance() {
	scheme := uintptr(colorSchemeLight)
	if *r.dark {
		scheme = colorSchemeDark
	}
	// The region holds no main web view, but the profile of its web view is read in the same way.
	if err := (&nativeWebview{core: r.core}).setColorScheme(scheme); err != nil {
		reportRegion(err)
	}
}

// PlaceDocument sets the document region with the CSS pixel insets of its surface and shows or hides it.
func (implementation) PlaceDocument(document unsafe.Pointer, left, top, right, bottom float64, visible bool) {
	region := documentRegionOf(document)
	if region == nil {
		reportRegion(errors.New("the placement names no document region"))
		return
	}
	for _, inset := range []float64{left, top, right, bottom} {
		if math.IsNaN(inset) || math.IsInf(inset, 0) {
			reportRegion(fmt.Errorf("the placement has an inset that is not finite: %v, %v, %v, %v", left, top, right, bottom))
			return
		}
	}
	region.frame = regionFrame{left: left, top: top, right: right, bottom: bottom, visible: visible, placed: true}
	if region.controller != 0 {
		region.place()
	}
}

// place sets the bounds of the controller from the insets of the region in the client area of its host and its visibility; a region
// that the host has not placed stays hidden.
func (r *documentRegion) place() {
	if r.frame.placed {
		bounds, err := regionBounds(r.host, r.frame)
		if err != nil {
			reportRegion(err)
			return
		}
		var result uintptr
		switch runtime.GOARCH {
		case "amd64":
			result = comCall(r.controller, controllerPutBounds, uintptr(unsafe.Pointer(&bounds)))
		case "arm64":
			words := (*[2]uintptr)(unsafe.Pointer(&bounds))
			result = comCall(r.controller, controllerPutBounds, words[0], words[1])
		default:
			reportRegion(fmt.Errorf("a RECT by value is not known on %s", runtime.GOARCH))
			return
		}
		if failedResult(result) {
			reportRegion(resultError("put_Bounds", result))
		}
	}
	visible := uintptr(0)
	if r.frame.visible {
		visible = 1
	}
	if result := comCall(r.controller, controllerPutIsVisible, visible); failedResult(result) {
		reportRegion(resultError("put_IsVisible", result))
	}
}

// regionBounds returns the rectangle of frame in the client area of host, in pixels: each inset converted with the DPI of the window
// of the host and rounded to the nearest pixel. Insets that meet leave the rectangle without size.
func regionBounds(host uintptr, frame regionFrame) (rect, error) {
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(host)
	if dpi == 0 {
		return rect{}, fmt.Errorf("the surface host %#x has no DPI", host)
	}
	var client rect
	if got, _, err := procGetClientRect.Call(host, uintptr(unsafe.Pointer(&client))); got == 0 {
		return rect{}, fmt.Errorf("GetClientRect %#x: %w", host, err)
	}
	scale := float64(dpi) / 96
	bounds := rect{
		left:   int32(math.Round(frame.left * scale)),
		top:    int32(math.Round(frame.top * scale)),
		right:  client.right - int32(math.Round(frame.right*scale)),
		bottom: client.bottom - int32(math.Round(frame.bottom*scale)),
	}
	bounds.right = max(bounds.right, bounds.left)
	bounds.bottom = max(bounds.bottom, bounds.top)
	return bounds, nil
}

// placeDocumentsOf places the regions of host again with their insets, after a change of its client size. It runs on the UI thread.
func placeDocumentsOf(host uintptr) {
	for _, region := range regionsOf(host) {
		if region.controller != 0 && region.frame.placed {
			region.place()
		}
	}
}

// regionsOf returns the regions of host.
func regionsOf(host uintptr) []*documentRegion {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	var regions []*documentRegion
	for _, region := range documentRegions.of {
		if region.host == host {
			regions = append(regions, region)
		}
	}
	return regions
}

// CloseDocument removes the document region: it ends its subscriptions and closes its controller.
func (implementation) CloseDocument(document unsafe.Pointer) {
	documentRegions.Lock()
	region := documentRegions.of[document]
	delete(documentRegions.of, document)
	documentRegions.Unlock()
	if region == nil {
		reportRegion(errors.New("the close names no document region"))
		return
	}
	region.close()
}

// close ends the subscriptions of the region and closes its controller; a controller that comes later is closed at once.
func (r *documentRegion) close() {
	r.closed = true
	if r.receiver != 0 {
		comCall(r.receiver, devToolsReceiverRemove, uintptr(r.receiverToken))
		comCall(r.receiver, slotRelease)
		r.receiver = 0
	}
	if r.core != 0 {
		for remove, token := range r.events {
			comCall(r.core, remove, uintptr(token))
		}
		comCall(r.core, slotRelease)
		r.core = 0
	}
	for _, handler := range r.handlers {
		comCall(handler, slotRelease)
	}
	r.handlers, r.events = nil, nil
	if r.controller != 0 {
		if result := comCall(r.controller, controllerClose); failedResult(result) {
			reportRegion(resultError("Close", result))
		}
		comCall(r.controller, slotRelease)
		r.controller = 0
	}
}

// closeDocumentsOf closes the regions of a host that is destroyed, whose windows Windows destroys with it.
func closeDocumentsOf(host uintptr) {
	for _, region := range regionsOf(host) {
		documentRegions.Lock()
		delete(documentRegions.of, unsafe.Pointer(region))
		documentRegions.Unlock()
		region.close()
	}
}

// The requests of the web views of the regions and the views at their local hosts (docs/spec/native-surfaces.md#document-regions-on-windows):
// each web view adds the filter http://soksak.* and answers a request of http://soksak.<owner>.localhost/<path> in
// WebResourceRequested with a response of its environment. A request whose address names no owner gets no response and goes to the
// network.

// The vtable slots of the web resource requests (WebView2.h).
const (
	// ICoreWebView2.
	webviewAddWebResourceRequested       = 55
	webviewAddWebResourceRequestedFilter = 57

	// ICoreWebView2Environment.
	environmentCreateWebResourceResponse = 4

	// ICoreWebView2WebResourceRequestedEventArgs and ICoreWebView2WebResourceRequest.
	resourceArgsGetRequest  = 3
	resourceArgsPutResponse = 5
	resourceRequestGetURI   = 3

	// COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL.
	webResourceContextAll = 0
)

// requestFilter is the filter of the requests that a web view answers: every address at a host that starts with soksak., whose owner
// ownerOfRequest reads.
const requestFilter = localHostScheme + localHostStart + "*"

// defaultIconPath is the path of the default icon request of the browser on Windows: WebView2 requests it of the host of a page
// that declares no icon.
const defaultIconPath = "/favicon.ico"

// coreHost is the owner of the core root of the views (docs/spec/plugin-processes.md, rule 4).
const coreHost = "core"

// The flags of SHCreateStreamOnFileEx: a stream that reads the file and lets other readers open it.
const (
	stgmRead          = 0x00000000
	stgmShareDenyNone = 0x00000040
)

var (
	shlwapi                    = sys.NewLazySystemDLL("shlwapi.dll")
	procSHCreateStreamOnFileEx = shlwapi.NewProc("SHCreateStreamOnFileEx")
	procSHCreateMemStream      = shlwapi.NewProc("SHCreateMemStream")
	viewPageDoctype            = regexp.MustCompile(`(?i)^<!doctype[^>]*>`)
	viewPageImportMap          = regexp.MustCompile(`(?i)<script\b[^>]*\btype\s*=\s*["']?importmap\b`)
	viewPageScriptEnd          = regexp.MustCompile(`(?i)</script`)
	pluginFileTypesByExtension = map[string]string{
		".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".json": "application/json",
		".wasm": "application/wasm", ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg",
		".webp": "image/webp", ".ico": "image/x-icon", ".woff2": "font/woff2", ".woff": "font/woff", ".ttf": "font/ttf",
		".otf": "font/otf", ".txt": "text/plain",
	}
)

// pluginFileType is the content type of a plugin file by its extension, application/octet-stream for any other extension.
func pluginFileType(path string) string {
	if kind, found := pluginFileTypesByExtension[strings.ToLower(filepath.Ext(path))]; found {
		return kind
	}
	return "application/octet-stream"
}

// insertViewImportMap inserts importMap after the doctype of page with the rule of the plugin-api function insertViewImportMap
// (docs/spec/plugin-processes.md, rule 4). The checks run in the order of that function, and the reasons are the texts of the shared
// cases of packages/plugin-api/contract/view-page.json.
func insertViewImportMap(page, importMap *string) (string, error) {
	switch {
	case page == nil:
		return "", errors.New("view page is missing")
	case importMap == nil:
		return "", errors.New("the view import map is not set")
	}
	doctype := viewPageDoctype.FindStringIndex(*page)
	switch {
	case doctype == nil:
		return "", errors.New("view page has no doctype at its start")
	case viewPageImportMap.MatchString(*page):
		return "", errors.New("view page has an import map")
	case *importMap == "":
		return "", errors.New("the view import map is empty")
	case viewPageScriptEnd.MatchString(*importMap):
		return "", errors.New("import map text ends a script element")
	}
	end := doctype[1]
	return (*page)[:end] + `<script type="importmap">` + *importMap + `</script>` + (*page)[end:], nil
}

// resourceAnswer is the response to a request: its status, its headers and its content, an IStream that the response takes.
type resourceAnswer struct {
	status  int
	reason  string
	headers []string
	content uintptr
}

// answerRequests adds the filter of the local hosts to the web view of the region and answers its requests.
func (r *documentRegion) answerRequests() error {
	if err := r.subscribe("add_WebResourceRequested", webviewAddWebResourceRequested, r.resourceRequested); err != nil {
		return err
	}
	filter, err := sys.UTF16PtrFromString(requestFilter)
	if err != nil {
		return err
	}
	if result := comCall(r.core, webviewAddWebResourceRequestedFilter, uintptr(unsafe.Pointer(filter)), webResourceContextAll); failedResult(result) {
		return resultError("AddWebResourceRequestedFilter", result)
	}
	return nil
}

// resourceRequested answers a request of the web view at a local host; a request of another address gets no response.
func (r *documentRegion) resourceRequested(args uintptr) {
	var request uintptr
	if result := comCall(args, resourceArgsGetRequest, uintptr(unsafe.Pointer(&request))); failedResult(result) {
		reportRegion(resultError("get_Request", result))
		return
	}
	defer comCall(request, slotRelease)
	var text uintptr
	if result := comCall(request, resourceRequestGetURI, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		reportRegion(resultError("get_Uri", result))
		return
	}
	address := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	owner, path := ownerOfRequest(address)
	// silent: an address that names no owner at a local host is a request of the network, which the web view sends itself.
	if owner == "" {
		return
	}
	answer := r.answer(address, owner, path)
	if err := r.respond(args, answer); err != nil {
		reportRegion(fmt.Errorf("the response to %s: %w", address, err))
	}
}

// answer returns the answer to the request of address at the local host of owner with its path.
func (r *documentRegion) answer(address, owner, path string) resourceAnswer {
	view := r.options.Channel != ""
	if view && owner == coreHost {
		return r.answerCore(path)
	}
	file, found := r.pluginFile(owner, path)
	if !found {
		return notFound(address)
	}
	info, err := os.Stat(file)
	if err != nil || !info.Mode().IsRegular() {
		// silent: WebView2 requests the default icon of a page that declares none on its own, a request that no page made.
		if path == defaultIconPath {
			return resourceAnswer{status: 404, reason: "Not Found"}
		}
		return notFound(address)
	}
	if view && decodedPath(path) == r.viewPage {
		return r.answerViewPage(address, file)
	}
	name, err := sys.UTF16PtrFromString(file)
	if err != nil {
		return notFound(address)
	}
	var stream uintptr
	// default: SHCreateStreamOnFileEx reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procSHCreateStreamOnFileEx.Call(uintptr(unsafe.Pointer(name)), stgmRead|stgmShareDenyNone, 0, 0, 0,
		uintptr(unsafe.Pointer(&stream))); failedResult(result) {
		logError("document view", fmt.Sprintf("plugin file %s is not read: %v", address, resultError("SHCreateStreamOnFileEx", result)))
		return notFound(address)
	}
	return resourceAnswer{status: 200, reason: "OK", content: stream,
		headers: []string{"Content-Type: " + pluginFileType(file), fmt.Sprintf("Content-Length: %d", info.Size())}}
}

// decodedPath is path with its percent escapes decoded, or path itself when an escape is not valid.
func decodedPath(path string) string {
	decoded, err := url.PathUnescape(path)
	if err != nil {
		return path
	}
	return decoded
}

// pluginFile returns the file of the plugin of the region at path, and false for a request of another owner, a region without a
// folder, a path that is not valid, and a path with an empty, . or .. segment, or a segment that holds \ or :, which Windows reads as
// a path separator or a volume name.
func (r *documentRegion) pluginFile(owner, path string) (string, bool) {
	if owner != r.options.Plugin || r.options.Folder == "" || !strings.HasPrefix(path, "/") {
		return "", false
	}
	decoded, err := url.PathUnescape(path)
	if err != nil {
		return "", false
	}
	segments := strings.Split(decoded[1:], "/")
	for _, segment := range segments {
		if segment == "" || segment == "." || segment == ".." || strings.ContainsAny(segment, "\\:\x00") {
			return "", false
		}
	}
	return filepath.Join(append([]string{r.options.Folder}, segments...)...), true
}

// notFound is the answer to a refused request of a plugin file, which the application log records.
func notFound(address string) resourceAnswer {
	logError("document view", "plugin file not found: "+address)
	return resourceAnswer{status: 404, reason: "Not Found"}
}

// answerViewPage answers the page of a view with the view import map after its doctype. A page that is not read, is not UTF-8 or
// that the insertion refuses answers 500 with a record that names its address and the reason.
func (r *documentRegion) answerViewPage(address, file string) resourceAnswer {
	refused := func(reason string) resourceAnswer {
		logError("document view", fmt.Sprintf("view page %s: %s", address, reason))
		return resourceAnswer{status: 500, reason: "Internal Server Error"}
	}
	read, err := os.ReadFile(file)
	if err != nil {
		return refused(err.Error())
	}
	if !utf8.Valid(read) {
		return refused("view page is not UTF-8")
	}
	coreRoot.Lock()
	importMap := coreRoot.importMap
	coreRoot.Unlock()
	html := string(read)
	page, err := insertViewImportMap(&html, importMap)
	if err != nil {
		return refused(err.Error())
	}
	logInfo("document view", fmt.Sprintf("view page %s holds the import map sha256 %x", address, sha256.Sum256([]byte(*importMap))))
	return bytesAnswer([]byte(page), "text/html", nil)
}

// answerCore answers a request of a view for the core root with the resolver of the application. A served file carries the origin
// of the view in Access-Control-Allow-Origin; a refused path answers 404 without it, and the resolver records the refusal.
func (r *documentRegion) answerCore(path string) resourceAnswer {
	coreRoot.Lock()
	resolve := coreRoot.resolve
	coreRoot.Unlock()
	if resolve == nil {
		return resourceAnswer{status: 404, reason: "Not Found"}
	}
	data, kind, found := resolve(r.options.Plugin, decodedPath(path))
	if !found {
		return resourceAnswer{status: 404, reason: "Not Found"}
	}
	origin := localHostScheme + localHostStart + r.options.Plugin + localHostEnd
	return bytesAnswer(data, kind, []string{"Access-Control-Allow-Origin: " + origin})
}

// bytesAnswer answers data with its content type, its length and the further headers.
func bytesAnswer(data []byte, kind string, headers []string) resourceAnswer {
	var first uintptr
	if len(data) > 0 {
		first = uintptr(unsafe.Pointer(&data[0]))
	}
	// SHCreateMemStream copies the bytes into the stream. default: it returns a null stream at a failure and sets no error.
	stream, _, _ := procSHCreateMemStream.Call(first, uintptr(len(data)))
	if stream == 0 {
		reportRegion(fmt.Errorf("SHCreateMemStream of %d bytes returned no stream", len(data)))
		return resourceAnswer{status: 500, reason: "Internal Server Error"}
	}
	return resourceAnswer{status: 200, reason: "OK", content: stream,
		headers: append([]string{"Content-Type: " + kind, fmt.Sprintf("Content-Length: %d", len(data))}, headers...)}
}

// respond gives answer to the request of args with a response of the environment of the region, which takes the content stream.
func (r *documentRegion) respond(args uintptr, answer resourceAnswer) error {
	if answer.content != 0 {
		defer comCall(answer.content, slotRelease)
	}
	reason, err := sys.UTF16PtrFromString(answer.reason)
	if err != nil {
		return err
	}
	headers, err := sys.UTF16PtrFromString(strings.Join(answer.headers, "\r\n"))
	if err != nil {
		return err
	}
	var response uintptr
	if result := comCall(r.environment, environmentCreateWebResourceResponse, answer.content, uintptr(answer.status),
		uintptr(unsafe.Pointer(reason)), uintptr(unsafe.Pointer(headers)), uintptr(unsafe.Pointer(&response))); failedResult(result) {
		return resultError("CreateWebResourceResponse", result)
	}
	defer comCall(response, slotRelease)
	if result := comCall(args, resourceArgsPutResponse, response); failedResult(result) {
		return resultError("put_Response", result)
	}
	return nil
}
