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

// The vtable slots of the WebView2 interfaces that only the regions call (WebView2.h); com.go declares those that the native web views
// call too.
const (
	// ICoreWebView2Controller.
	controllerPutZoomFactor = 8

	// ICoreWebView2.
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

	// ICoreWebView2_8 and ICoreWebView2_11.
	webview8GetIsMuted                            = 83
	webview8GetIsDocumentPlayingAudio             = 87
	webview11CallDevToolsProtocolMethodForSession = 99

	// ICoreWebView2NavigationStartingEventArgs.
	navigationStartingArgsGetURI = 3

	// ICoreWebView2NavigationCompletedEventArgs.
	navigationArgsGetIsSuccess      = 3
	navigationArgsGetWebErrorStatus = 4

	// ICoreWebView2DevToolsProtocolEventReceiver and ICoreWebView2DevToolsProtocolEventReceivedEventArgs.
	devToolsReceiverAdd          = 3
	devToolsReceiverRemove       = 4
	devToolsArgsGetParameterJSON = 3
)

// The interfaces that the regions ask the web view for (WebView2.h).
var (
	iidWebview8  = sys.GUID{Data1: 0xe9632730, Data2: 0x6e1e, Data3: 0x43ab, Data4: [8]byte{0xb7, 0xb8, 0x7b, 0x2c, 0x9e, 0x62, 0xe0, 0x94}}
	iidWebview11 = sys.GUID{Data1: 0x0be78e56, Data2: 0xc193, Data3: 0x4051, Data4: [8]byte{0xb9, 0x43, 0x23, 0xb4, 0x60, 0xc0, 0x8b, 0xdb}}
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
// that script reports the form flag of its frame document, the scroll position and the link under the pointer.
const (
	regionWorld   = "soksak-region"
	regionBinding = "soksakRegion"
)

// regionScript is the script of a region in its isolated world of each frame document. In every frame it generates an identifier for
// its frame document and reports the form flag: set at the first trusted input event on a form field or a contenteditable element,
// and cleared at a form submit and at pagehide. The identifier comes from crypto.getRandomValues, because crypto.randomUUID exists only
// in a secure context and a region loads http addresses too. In every frame it reports a trusted pointerdown of the primary button,
// the press of the left button on the region. In the main frame document of a plugin address it reports each message
// event of its window with the checks of the message script of the other systems: the JSON text of a value that is plain JSON, or the
// reason that it is not. In the main frame it holds the element and request streams of the document script of the other systems with
// its functions soksakSnapshot and soksakStream, and reports that its document has parsed, that the element tree changed after the
// last snapshot and each batch of request entries. In the main frame it also reports the scroll position of the document at
// each scroll event, which the document of a hidden region also receives, and the address of the link under the pointer at mouseover
// and mouseout.
const regionScript = `(() => {
  const report = (value) => globalThis.` + regionBinding + `(JSON.stringify(value));
  const frame = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
  let edited = false;
  addEventListener("input", (event) => {
    if (edited || !event.isTrusted) return;
    const target = event.composedPath()[0];
    if (!(target instanceof Element) || !(target.matches("input, textarea, select") || target.isContentEditable)) return;
    edited = true;
    report({ form: { frame, edited: true } });
  }, true);
  const clear = () => {
    if (!edited) return;
    edited = false;
    report({ form: { frame, edited: false } });
  };
  addEventListener("submit", clear, true);
  addEventListener("pagehide", clear);
  addEventListener("pointerdown", (event) => {
    if (event.isTrusted && event.button === 0) report({ press: true });
  }, true);
  if (window.top !== window) return;
  if (location.protocol === "http:" && /^soksak\.[^.]+\.localhost$/.test(location.hostname)) {
    const refusal = (value, ancestors) => {
      if (value === null || typeof value === "string" || typeof value === "boolean") return "";
      if (typeof value === "number") return Number.isFinite(value) ? "" : "the message holds a number that is not finite, which is not JSON";
      if (typeof value !== "object") return "the message holds " + (value === undefined ? "undefined" : "a " + typeof value) + ", which is not JSON";
      const array = Array.isArray(value);
      const proto = Object.getPrototypeOf(value);
      if (proto !== null && proto !== (array ? Array.prototype : Object.prototype)) {
        const type = proto.constructor?.name || "object";
        return "the message holds " + (/^[AEIO]/.test(type) ? "an " : "a ") + type + ", which is not JSON";
      }
      if (ancestors.includes(value)) return "the message holds a cycle, which is not JSON";
      const keys = Reflect.ownKeys(value).filter((key) => !(array && key === "length"));
      if (keys.length !== Object.keys(value).length) return "the message holds a property that JSON does not keep, which is not JSON";
      for (const item of array ? value : Object.values(value)) {
        const reason = refusal(item, [...ancestors, value]);
        if (reason) return reason;
      }
      return "";
    };
    addEventListener("message", (event) => {
      if (event.source !== window) return;
      let reason = "";
      try { reason = refusal(event.data, []); } catch (error) { reason = "the message could not be read: " + String(error); }
      report(reason ? { refusal: reason } : { message: JSON.stringify(event.data) });
    });
  }
  let elements = false;
  let marked = false;
  const identities = new WeakMap();
  let identity = 0;
  const identityOf = (element) => {
    let value = identities.get(element);
    if (value === undefined) {
      value = ++identity;
      identities.set(element, value);
    }
    return value;
  };
  const tree = new MutationObserver(() => {
    if (marked) return;
    marked = true;
    report({ changed: true });
  });
  globalThis.soksakSnapshot = (seq) => {
    marked = false;
    const nodes = [];
    let total = 0;
    const walk = (element, depth) => {
      total++;
      if (nodes.length < 500) nodes.push({ node: identityOf(element), depth, tag: element.localName, id: element.getAttribute("id") ?? "",
        class: element.getAttribute("class") ?? "" });
      for (const child of element.children) walk(child, depth + 1);
    };
    if (document.documentElement) walk(document.documentElement, 0);
    return JSON.stringify({ type: "snapshot", seq, nodes, total, truncated: total > 500 });
  };
  let resources = null;
  const entry = (item) => ({ url: item.name, type: item.entryType === "navigation" ? "navigation" : (item.initiatorType || "other"),
    start: item.startTime, duration: item.duration });
  globalThis.soksakStream = (name, on) => {
    if (name === "elements") {
      if (on === elements) return null;
      elements = on;
      if (on) {
        tree.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["id", "class"] });
        marked = true;
        report({ changed: true });
      } else {
        tree.disconnect();
        marked = false;
      }
      return null;
    }
    if (name === "requests") {
      if (on === (resources !== null)) return null;
      if (on) {
        report({ requests: JSON.stringify({ type: "entries", entries: performance.getEntriesByType("navigation").map(entry) }) });
        resources = new PerformanceObserver((list) => report({ requests: JSON.stringify({ type: "entries", entries: list.getEntries().map(entry) }) }));
        resources.observe({ type: "resource", buffered: true });
      } else {
        resources.disconnect();
        resources = null;
      }
      return null;
    }
    throw new Error("unknown stream " + name);
  };
  addEventListener("pageshow", (event) => {
    if (!event.persisted) return;
    if (elements) {
      tree.disconnect();
      elements = false;
      marked = false;
    }
    if (resources !== null) {
      resources.disconnect();
      resources = null;
    }
    report({ ready: true });
  });
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", () => report({ ready: true }), { once: true });
  else report({ ready: true });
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
	// committed tells that the main frame committed a document, and forms holds the identifiers of the frame documents that hold a
	// form flag.
	committed bool
	forms     map[string]bool
	// committedAddress is the address of the committed main frame document, which decides whether a post goes to it, and message
	// is the receiver of the messages of the plugin document, nil until the host sets it.
	committedAddress string
	message          func(string)
	// event is the receiver of the events of the region, nil until the host sets it.
	event func(string)
	// stream is the receiver of the stream messages, nil until the host sets it. streams holds the state of the streams.
	stream  func(string)
	streams regionStreams
	// binaries is the binary store of the region by id, and binaryTotal the number of bytes that it holds.
	binaries    map[string]binaryEntry
	binaryTotal int
	// viewMessage, viewEnded and viewResponsiveness are the receivers of the view channel, and unresponsive tells that the process of
	// the page stopped answering and has not answered again (document_view.go).
	viewMessage        func(string)
	viewEnded          func()
	viewResponsiveness func(bool)
	unresponsive       bool
	// documentScripts are the document scripts that the host added before the controller came, in their order (document_view.go).
	documentScripts []string
	// navigating is the address of the main frame navigation that started and has not completed, whose request no document sends.
	navigating string
	// boxReplies holds the reply of each box query that has not answered, by its number, which the close answers as closed.
	boxReplies map[int]func(string)
	boxCount   int
	// events holds the token of each event subscription of the web view by its remove slot, and handlers the handlers, which the close
	// releases; receivers are the DevTools event receivers of the region with their subscriptions.
	events    map[int]int64
	handlers  []uintptr
	receivers []regionReceiver
	// background tells that a dialog is open, loaded that the region finished a load, blur is the blurred still that the region shows
	// for the background, and captures numbers the captures of the still, of which capturing tells that the last one runs. covers
	// are the windows that lie above the controller at the bounds of the region.
	background, loaded, capturing bool
	captures                      int
	blur                          *regionBlur
	covers                        []*regionCover
}

// regionReceiver is a DevTools event receiver of a region and the token of its subscription.
type regionReceiver struct {
	receiver uintptr
	token    int64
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
// creation runs, err the failure of the creation, and waiting the regions that wait for it; ending tells that the end of the store of the
// directory runs (EndDocumentStore). regionEnvironments holds them by directory until the end of their store, and the UI thread alone
// reads and writes them.
type regionEnvironment struct {
	environment uintptr
	err         error
	waiting     []func(environment uintptr, err error)
	ending      bool
}

var regionEnvironments = map[string]*regionEnvironment{}

// regionBrowserArguments are the browser arguments of the environments of the regions: none, and in a diagnostic build the argument
// that switches the native occlusion detection off (document_draw_covered.go).
var regionBrowserArguments string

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
		if entry.ending {
			return errors.New("the data store of the directory is ending")
		}
		if entry.environment != 0 || entry.err != nil {
			ready(entry.environment, entry.err)
			return nil
		}
		entry.waiting = append(entry.waiting, ready)
		return nil
	}
	// WebView2 runs in the single-threaded apartment of the UI thread, as a framework initializes COM on it; a thread that holds that
	// apartment already answers S_FALSE, a success, which CoInitializeEx of golang.org/x/sys/windows returns as the error Errno(1).
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil && err != sys.Errno(resultFalse) {
		return fmt.Errorf("the COM apartment of the UI thread: %w", err)
	}
	entry := &regionEnvironment{waiting: []func(uintptr, error){ready}}
	regionEnvironments[directory] = entry
	if err := webviewloader.CreateCoreWebView2EnvironmentWithOptions(environmentCompletion{directory: directory},
		webviewloader.WithUserDataFolder(directory), webviewloader.WithAdditionalBrowserArguments(regionBrowserArguments)); err != nil {
		delete(regionEnvironments, directory)
		return fmt.Errorf("the WebView2 environment of %s: %w", directory, err)
	}
	return nil
}

// AfterDocumentEnvironmentCreated calls done when WebView2 answered the creation of the environment of the data store of directory,
// after the regions that waited for it asked it for their controllers, and at once when no creation of the directory runs. A test of
// the end of a store waits for it to close a region whose controller WebView2 has not given. Call it on the UI thread, where done runs.
func AfterDocumentEnvironmentCreated(directory string, done func()) {
	if entry := regionEnvironments[directory]; entry != nil && !entry.ending && entry.environment == 0 && entry.err == nil {
		entry.waiting = append(entry.waiting, func(uintptr, error) { done() })
		return
	}
	done()
}

// webviewGetBrowserProcessID is the slot of ICoreWebView2::get_BrowserProcessId.
const webviewGetBrowserProcessID = 37

// storeEndWindow is the hidden window of the controllers that the ends of the stores create. The UI thread creates it at the first end
// and keeps it for the process.
var storeEndWindow = sync.OnceValues(func() (uintptr, error) {
	return createWindow("soksak-store-end", procDefWindowProcW.Addr(), 0, 0)
})

// DocumentStoreIsOpen reports whether the platform holds the data store of the documents of directory, the WebView2 environment of
// its regions, an ending store included. It runs on the UI thread through its queue, so call it on any thread but the UI thread.
func DocumentStoreIsOpen(directory string) (bool, error) {
	var open bool
	err := onUIThreadAndWait(func() { open = regionEnvironments[directory] != nil })
	return open, err
}

// storeEnd is the answer of the controller of the end of a store: a handle of the browser process of the store, 0 when the environment
// was never created, and the failure of the controller.
type storeEnd struct {
	browser sys.Handle
	err     error
}

// EndDocumentStore ends the data store of the documents of directory and returns when it ended. WebView2 writes the user data folder
// from the browser process of the environment of the directory, which the creation of the environment starts and which the environment
// names only through a web view (docs/spec/native-surfaces.md#document-regions-on-windows), so the end waits for an environment that is
// being created, creates a controller of the environment, opens a handle of the browser process of its web view, closes the controller,
// releases the environment, waits on the handle until the process ended and then removes the store, so a later region of the directory
// creates a new environment. It refuses a directory that is not absolute, a directory without a store, a store that is already ending
// and an open document of the directory. The wait blocks its thread while the UI thread runs the messages of the controller, so it
// refuses to run on the UI thread; call it on any other thread.
func EndDocumentStore(directory string) error {
	if !filepath.IsAbs(directory) {
		return fmt.Errorf("the data store directory %q is not absolute", directory)
	}
	if onUIThread() {
		return errors.New("the end of a data store waits for its browser process and does not run on the UI thread")
	}
	answered := make(chan storeEnd, 1)
	var refused error
	if err := onUIThreadAndWait(func() { refused = startStoreEnd(directory, func(end storeEnd) { answered <- end }) }); err != nil {
		return err
	}
	if refused != nil {
		return refused
	}
	// WebView2 answers the creation of the environment and of the controller of the end on the UI thread, and the signal of the handle
	// is the event of the end of the process, so neither wait has a bound of its own.
	end := <-answered
	ended := end.err
	if end.browser != 0 {
		if event, err := sys.WaitForSingleObject(end.browser, sys.INFINITE); err != nil {
			ended = fmt.Errorf("the wait for the browser process of the data store %s: %w", directory, err)
		} else if event != sys.WAIT_OBJECT_0 {
			ended = fmt.Errorf("the wait for the browser process of the data store %s answered %#x", directory, event)
		}
		sys.CloseHandle(end.browser)
	}
	if err := onUIThreadAndWait(func() { delete(regionEnvironments, directory) }); err != nil {
		return errors.Join(ended, err)
	}
	return ended
}

// startStoreEnd refuses the end of the store of directory or marks it ending and gives ended the answer of the controller of the end,
// once the creation of the environment answered. It runs on the UI thread.
func startStoreEnd(directory string, ended func(storeEnd)) error {
	entry := regionEnvironments[directory]
	switch {
	case entry == nil:
		return fmt.Errorf("no data store of the directory %s is open", directory)
	case entry.ending:
		return errors.New("the store of the directory is already ending")
	}
	documentRegions.Lock()
	open := false
	for _, region := range documentRegions.of {
		open = open || region.options.Directory == directory
	}
	documentRegions.Unlock()
	if open {
		return errors.New("a document of the directory is open")
	}
	entry.ending = true
	if entry.environment == 0 && entry.err == nil {
		entry.waiting = append(entry.waiting, func(uintptr, error) { endStore(directory, entry, ended) })
		return nil
	}
	endStore(directory, entry, ended)
	return nil
}

// endStore creates the controller of the end of the store of directory in the hidden window of the ends, gives ended a handle of the
// browser process of its web view, closes the controller and releases the environment. A store whose environment was not created has
// no browser process. It runs on the UI thread.
func endStore(directory string, entry *regionEnvironment, ended func(storeEnd)) {
	if entry.environment == 0 {
		ended(storeEnd{})
		return
	}
	environment := entry.environment
	finish := func(end storeEnd) {
		comCall(environment, slotRelease)
		entry.environment = 0
		if end.err != nil {
			end.err = fmt.Errorf("the controller of the end of the data store %s: %w", directory, end.err)
		}
		ended(end)
	}
	window, err := storeEndWindow()
	if err != nil {
		finish(storeEnd{err: fmt.Errorf("its window: %w", err)})
		return
	}
	handler := newHandler(handlerVtables().valued, func(result, controller uintptr) {
		if failedResult(result) || controller == 0 {
			finish(storeEnd{err: resultError("CreateCoreWebView2Controller", result)})
			return
		}
		browser, err := browserOf(controller)
		if closed := comCall(controller, controllerClose); failedResult(closed) {
			// A controller that did not close keeps the browser process running, so the end does not wait for it.
			if browser != 0 {
				sys.CloseHandle(browser)
			}
			browser, err = 0, errors.Join(err, resultError("Close", closed))
		}
		finish(storeEnd{browser: browser, err: err})
	})
	defer comCall(handler, slotRelease)
	if result := comCall(environment, environmentCreateController, window, handler); failedResult(result) {
		finish(storeEnd{err: resultError("CreateCoreWebView2Controller", result)})
	}
}

// browserOf opens a handle of the browser process of the web view of controller while the web view runs in it, so the handle names
// that process and no later one.
func browserOf(controller uintptr) (sys.Handle, error) {
	var core uintptr
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failedResult(result) || core == 0 {
		return 0, resultError("get_CoreWebView2", result)
	}
	defer comCall(core, slotRelease)
	var id uint32
	if result := comCall(core, webviewGetBrowserProcessID, uintptr(unsafe.Pointer(&id))); failedResult(result) || id == 0 {
		return 0, resultError("get_BrowserProcessId", result)
	}
	browser, err := sys.OpenProcess(sys.SYNCHRONIZE, false, id)
	if err != nil {
		return 0, fmt.Errorf("the browser process %d: %w", id, err)
	}
	return browser, nil
}

// onUIThreadAndWait runs task on the UI thread through its queue and returns when it returned.
func onUIThreadAndWait(task func()) error {
	done := make(chan struct{})
	if err := post(func() { defer close(done); task() }); err != nil {
		return err
	}
	<-done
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
	region := &documentRegion{host: host.window, options: options, changed: changed, zoom: 1, events: map[int]int64{},
		forms: map[string]bool{}, boxReplies: map[int]func(string){}}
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
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&r.core))); failedResult(result) || r.core == 0 {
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
		{"add_NavigationStarting", webviewAddNavigationStarting, r.navigationStarted},
		{"add_SourceChanged", webviewAddSourceChanged, func(uintptr) { r.sourceChanged() }},
		{"add_DocumentTitleChanged", webviewAddDocumentTitleChanged, func(uintptr) { r.titleChanged() }},
		{"add_HistoryChanged", webviewAddHistoryChanged, func(uintptr) { r.historyChanged() }},
		{"add_NavigationCompleted", webviewAddNavigationCompleted, r.navigationCompleted},
		{"add_ContentLoading", webviewAddContentLoading, func(uintptr) { r.contentLoading() }},
		{"add_ProcessFailed", webviewAddProcessFailed, r.processFailed},
	} {
		if err := r.subscribe(event.name, event.add, event.invoke); err != nil {
			return err
		}
	}
	if err := r.answerRequests(); err != nil {
		return err
	}
	if err := r.watchViewChannel(); err != nil {
		return err
	}
	if err := r.addDocumentScripts(); err != nil {
		return err
	}
	if err := r.receive("Runtime.bindingCalled", r.bindingCalled); err != nil {
		return err
	}
	if err := r.receive("Target.attachedToTarget", r.attachedToTarget); err != nil {
		return err
	}
	// The DevTools Protocol answers the calls of a web view in their order, so the answer of the script is the last: the region
	// navigates after it, and the script runs in the first document.
	return r.addScript("", func(string) { r.scriptAdded() })
}

// receive subscribes invoke to the DevTools event of the name of every session of the web view.
func (r *documentRegion) receive(event string, invoke func(args uintptr)) error {
	name, err := sys.UTF16PtrFromString(event)
	if err != nil {
		return err
	}
	var receiver regionReceiver
	if result := comCall(r.core, webviewGetDevToolsProtocolEventReceiver, uintptr(unsafe.Pointer(name)), uintptr(unsafe.Pointer(&receiver.receiver))); failedResult(result) {
		return resultError("GetDevToolsProtocolEventReceiver "+event, result)
	}
	handler := newHandler(handlerVtables().valued, func(_, args uintptr) { invoke(args) })
	if result := comCall(receiver.receiver, devToolsReceiverAdd, handler, uintptr(unsafe.Pointer(&receiver.token))); failedResult(result) {
		comCall(handler, slotRelease)
		comCall(receiver.receiver, slotRelease)
		return resultError("add_DevToolsProtocolEventReceived "+event, result)
	}
	r.handlers = append(r.handlers, handler)
	r.receivers = append(r.receivers, receiver)
	return nil
}

// addScript adds the script of the region with its binding to the frames of a session of the DevTools Protocol, "" for the session
// of the page, and attaches the frames of other sites that the frames of the session hold. added runs at the answer of the script, the
// last of the calls, when it is not nil. The isolated world of the script exists only while the Page domain is enabled, and
// Runtime.bindingCalled comes only while the Runtime domain is enabled; on Windows the binding was never called without Page.enable.
// A frame of another site is a target of its own, which waits for the DevTools Protocol at its start, so its script runs before the
// scripts of the frame.
func (r *documentRegion) addScript(session string, added func(string)) error {
	script, err := json.Marshal(map[string]string{"source": regionScript, "worldName": regionWorld})
	if err != nil {
		return err
	}
	binding, err := json.Marshal(map[string]string{"name": regionBinding, "executionContextName": regionWorld})
	if err != nil {
		return err
	}
	for _, call := range []struct {
		method, params string
		answered       func(string)
	}{
		{"Page.enable", "{}", nil},
		{"Runtime.enable", "{}", nil},
		{"Runtime.addBinding", string(binding), nil},
		{"Target.setAutoAttach", `{"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}`, nil},
		{"Page.addScriptToEvaluateOnNewDocument", string(script), added},
	} {
		if err := r.devToolsIn(session, call.method, call.params, call.answered); err != nil {
			return err
		}
	}
	return nil
}

// attachedToTarget adds the script of the region to a frame of another site that the region attached and lets the frame run. Another
// target that the region attached, such as a worker, only runs on.
func (r *documentRegion) attachedToTarget(args uintptr) {
	parameters, err := devToolsParameters(args)
	if err != nil {
		reportRegion(err)
		return
	}
	var attached struct {
		SessionID  string `json:"sessionId"`
		TargetInfo struct {
			Type string `json:"type"`
		} `json:"targetInfo"`
	}
	if err := json.Unmarshal([]byte(parameters), &attached); err != nil || attached.SessionID == "" {
		reportRegion(fmt.Errorf("Target.attachedToTarget names no session: %s", parameters))
		return
	}
	if attached.TargetInfo.Type == "iframe" {
		if err := r.addScript(attached.SessionID, nil); err != nil {
			reportRegion(err)
		}
	}
	if err := r.devToolsIn(attached.SessionID, "Runtime.runIfWaitingForDebugger", "{}", nil); err != nil {
		reportRegion(err)
	}
}

// devToolsParameters reads the parameters of a DevTools event, which WebView2 allocates and this function frees.
func devToolsParameters(args uintptr) (string, error) {
	var text uintptr
	if result := comCall(args, devToolsArgsGetParameterJSON, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return "", resultError("get_ParameterObjectAsJson", result)
	}
	parameters := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	return parameters, nil
}

// devTools calls method of the DevTools Protocol of the page of the web view with params, and gives the JSON answer to answered when
// it is not nil and the region is open; a refusal that comes later is written to the application log.
func (r *documentRegion) devTools(method, params string, answered func(answer string)) error {
	return r.devToolsIn("", method, params, answered)
}

// devToolsIn calls method of the DevTools Protocol in session, "" for the session of the page, as devTools does.
func (r *documentRegion) devToolsIn(session, method, params string, answered func(answer string)) error {
	return r.callDevTools(session, method, params, func(answer string, err error) {
		if err != nil {
			reportRegion(err)
			return
		}
		if answered != nil && !r.closed {
			answered(answer)
		}
	})
}

// callDevTools calls method of the DevTools Protocol in session, "" for the session of the page, with params, and gives done the JSON
// answer or the refusal when the call ends. A session other than the page goes through CallDevToolsProtocolMethodForSession of
// ICoreWebView2_11.
func (r *documentRegion) callDevTools(session, method, params string, done func(answer string, err error)) error {
	methodText, err := sys.UTF16PtrFromString(method)
	if err != nil {
		return err
	}
	paramsText, err := sys.UTF16PtrFromString(params)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, func(result, answer uintptr) {
		var text string
		if answer != 0 {
			text = sys.UTF16ToString(wideAt(answer))
		}
		if failedResult(result) {
			done("", fmt.Errorf("%w: %s", resultError(method, result), text))
			return
		}
		done(text, nil)
	})
	defer comCall(handler, slotRelease)
	if session == "" {
		if result := comCall(r.core, webviewCallDevToolsProtocolMethod, uintptr(unsafe.Pointer(methodText)), uintptr(unsafe.Pointer(paramsText)), handler); failedResult(result) {
			return resultError(method, result)
		}
		return nil
	}
	sessionText, err := sys.UTF16PtrFromString(session)
	if err != nil {
		return err
	}
	core, err := queryInterface(r.core, &iidWebview11, "ICoreWebView2_11")
	if err != nil {
		return err
	}
	defer comCall(core, slotRelease)
	if result := comCall(core, webview11CallDevToolsProtocolMethodForSession, uintptr(unsafe.Pointer(sessionText)), uintptr(unsafe.Pointer(methodText)), uintptr(unsafe.Pointer(paramsText)), handler); failedResult(result) {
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

// navigationStarted counts a navigation that starts, keeps its address until it completes and marks the region loading.
func (r *documentRegion) navigationStarted(args uintptr) {
	address, err := readComText(args, navigationStartingArgsGetURI, "get_Uri")
	if err != nil {
		reportRegion(err)
	}
	r.navigating = address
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
	r.navigating = ""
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
	r.loadEnded()
}

// bindingCalled takes a report of the script of the region, {scroll: {x, y}} or {link}.
func (r *documentRegion) bindingCalled(args uintptr) {
	parameters, err := devToolsParameters(args)
	if err != nil {
		reportRegion(err)
		return
	}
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
		Form   *struct {
			Frame  string `json:"frame"`
			Edited bool   `json:"edited"`
		} `json:"form"`
		Message  *string `json:"message"`
		Refusal  *string `json:"refusal"`
		Press    bool    `json:"press"`
		Ready    bool    `json:"ready"`
		Changed  bool    `json:"changed"`
		Requests *string `json:"requests"`
	}
	if err := json.Unmarshal([]byte(call.Payload), &report); err != nil {
		reportRegion(fmt.Errorf("the report of the region script is not JSON: %w", err))
		return
	}
	if report.Press {
		if r.event != nil {
			r.event(`{"type":"click"}`)
		}
		return
	}
	if report.Ready || report.Changed || report.Requests != nil {
		r.streamReported(report.Ready, report.Changed, report.Requests)
		return
	}
	if report.Message != nil {
		r.sendMessage(`{"message":` + *report.Message + `}`)
		return
	}
	if report.Refusal != nil {
		logInfo("document view", fmt.Sprintf("message without data: %s (%s)", *report.Refusal, r.committedOrNone()))
		r.sendMessage(refusalReply(*report.Refusal))
		return
	}
	if report.Form != nil {
		if report.Form.Frame == "" {
			reportRegion(errors.New("the form report of the region script names no frame"))
			return
		}
		if report.Form.Edited {
			r.forms[report.Form.Frame] = true
		} else {
			delete(r.forms, report.Form.Frame)
		}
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

// contentLoading marks the commit of a main frame document, which replaces every frame document, so every form flag is cleared.
func (r *documentRegion) contentLoading() {
	r.committed = true
	clear(r.forms)
	source, err := r.readText("get_Source", webviewGetSource)
	if err != nil {
		reportRegion(err)
		source = ""
	}
	r.committedAddress = source
	r.streamsReplaced()
}

// committedOrNone returns the address of the committed document, or (no document) before the first commit.
func (r *documentRegion) committedOrNone() string {
	if r.committedAddress == "" {
		return "(no document)"
	}
	return r.committedAddress
}

// sendMessage gives text to the message receiver of an open region; a region without a receiver drops it, as on the other systems.
func (r *documentRegion) sendMessage(text string) {
	if !r.closed && r.message != nil {
		r.message(text)
	}
}

// SetDocumentEvent receives the events of the region: {"type": "click"} at each press of the left button on it, which the script of
// the region reports from a trusted pointerdown of the primary button in each frame document.
func (implementation) SetDocumentEvent(document unsafe.Pointer, event func(value string)) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the event receiver names no document region")
	}
	region.event = event
	return nil
}

// SetDocumentMessage receives the messages of plugin documents as {"message": value} or {"error": reason}.
func (implementation) SetDocumentMessage(document unsafe.Pointer, message func(value string)) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the message receiver names no document region")
	}
	region.message = message
	return nil
}

// PostDocument posts the JSON value text to the committed plugin document of the plugin of the region: the document parses the text
// in its page world, and the message receiver gets an exception of the post as {"error": "post failed: <exception>"}. It returns
// false for a text that is not UTF-8, a closed region and a committed document that is not at the local host of the plugin.
func (implementation) PostDocument(document unsafe.Pointer, text string) bool {
	region := documentRegionOf(document)
	if region == nil || region.core == 0 || region.options.Plugin == "" || !utf8.ValidString(text) {
		return false
	}
	// silent: the owner alone decides the post, and the path of the committed document does not.
	if owner, _ := ownerOfRequest(region.committedAddress); owner != region.options.Plugin {
		return false
	}
	// The JSON text of a string is a JavaScript string literal, and the script returns the text of a thrown value.
	expression := `(() => { try { window.postMessage(JSON.parse(` + jsonString(text) +
		`), location.origin); return ""; } catch (error) { return String(error); } })()`
	params, err := json.Marshal(map[string]any{"expression": expression, "returnByValue": true})
	if err != nil {
		reportRegion(err)
		return false
	}
	failed := func(reason string) { region.sendMessage(refusalReply("post failed: " + reason)) }
	if err := region.callDevTools("", "Runtime.evaluate", string(params), func(answer string, err error) {
		if err != nil {
			failed(err.Error())
			return
		}
		var evaluated struct {
			Result struct {
				Value any `json:"value"`
			} `json:"result"`
			ExceptionDetails *struct {
				Text string `json:"text"`
			} `json:"exceptionDetails"`
		}
		switch err := json.Unmarshal([]byte(answer), &evaluated); {
		case err != nil:
			failed(fmt.Sprintf("Runtime.evaluate answered no result: %s", answer))
		case evaluated.ExceptionDetails != nil:
			failed(evaluated.ExceptionDetails.Text)
		case evaluated.Result.Value != "":
			failed(fmt.Sprint(evaluated.Result.Value))
		}
	}); err != nil {
		reportRegion(err)
		return false
	}
	return true
}

// jsonString is the JSON text of a string.
func jsonString(text string) string {
	// silent: a string always has a JSON text, so Marshal returns no error for it.
	quoted, _ := json.Marshal(text)
	return string(quoted)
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
	r.placeCovers()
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

// regionClosedReply is the reply of a query and a box query of a region that is closed.
const regionClosedReply = `{"error":"the document region is closed"}`

// refusalReply returns the JSON reply {error} of a refusal.
func refusalReply(text string) string {
	// silent: a map of strings always has a JSON text, so Marshal returns no error for it.
	reply, _ := json.Marshal(map[string]string{"error": text})
	return string(reply)
}

// QueryDocument answers the media, capture and form state of the region (docs/spec/native-surfaces.md#document-regions-on-windows):
// media is the audible audio of the web view while it is not muted, capture is false because WebView2 reports no capture state, and
// form is whether a frame document holds a form flag. The reply comes during the call.
func (implementation) QueryDocument(document unsafe.Pointer, reply func(value string)) {
	region := documentRegionOf(document)
	if region == nil {
		reply(regionClosedReply)
		return
	}
	media, err := region.audible()
	if err != nil {
		reply(refusalReply(err.Error()))
		return
	}
	text, err := json.Marshal(struct {
		Media   bool `json:"media"`
		Capture bool `json:"capture"`
		Form    bool `json:"form"`
	}{media, false, len(region.forms) > 0})
	if err != nil {
		reply(refusalReply(err.Error()))
		return
	}
	reply(string(text))
}

// audible tells whether the web view of the region plays audible audio and is not muted. A region whose controller has not come has
// played nothing.
func (r *documentRegion) audible() (bool, error) {
	if r.core == 0 {
		return false, nil
	}
	core, err := queryInterface(r.core, &iidWebview8, "ICoreWebView2_8")
	if err != nil {
		return false, err
	}
	defer comCall(core, slotRelease)
	var playing, muted int32
	if result := comCall(core, webview8GetIsDocumentPlayingAudio, uintptr(unsafe.Pointer(&playing))); failedResult(result) {
		return false, resultError("get_IsDocumentPlayingAudio", result)
	}
	if result := comCall(core, webview8GetIsMuted, uintptr(unsafe.Pointer(&muted))); failedResult(result) {
		return false, resultError("get_IsMuted", result)
	}
	return playing != 0 && muted == 0, nil
}

// boxesFunction is the fixed script of the box query (docs/spec/native-surfaces.md#box-query), a function of the selector and the
// JSON text of the property names that returns the JSON text of its reply. Each refusal is an error object.
const boxesFunction = `function (selector, properties) {
  const measure = () => {
    let names;
    try { names = JSON.parse(properties); } catch (error) { return { error: "properties must be a JSON array" }; }
    if (!Array.isArray(names)) return { error: "properties must be an array" };
    for (const name of names) {
      if (typeof name !== "string") return { error: "property must be a string" };
      if (!/^[a-z][a-z0-9-]*$/.test(name) || !CSS.supports(name, "inherit")) return { error: "unknown style property " + name };
    }
    let found;
    try { found = document.querySelectorAll(selector); } catch (error) { return { error: "invalid selector " + selector + ": " + error.message }; }
    const boxes = [];
    for (const element of Array.prototype.slice.call(found, 0, 500)) {
      const rect = element.getBoundingClientRect();
      const computed = getComputedStyle(element);
      const style = {};
      for (const name of names) style[name] = computed.getPropertyValue(name);
      boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, style });
    }
    return { total: found.length, truncated: found.length > 500, boxes };
  };
  return JSON.stringify(measure());
}`

// BoxDocument measures the elements of the main frame document of the region that match selector, in the isolated world of the
// script of the region (docs/spec/native-surfaces.md#document-regions-on-windows). A refusal before the script replies during the
// call, and the reply of the script comes later on the UI thread.
func (implementation) BoxDocument(document unsafe.Pointer, selector, properties string, reply func(value string)) {
	region := documentRegionOf(document)
	switch {
	case region == nil:
		reply(regionClosedReply)
	case selector == "":
		reply(refusalReply("selector must not be empty"))
	case !region.committed:
		reply(refusalReply("the document region shows no page"))
	default:
		region.boxCount++
		number := region.boxCount
		region.boxReplies[number] = reply
		region.measure(number, selector, properties)
	}
}

// measure runs the box query number with the fixed script in the isolated world of the main frame.
func (r *documentRegion) measure(number int, selector, properties string) {
	answer := func(text string) {
		reply, waits := r.boxReplies[number]
		// silent: the close answered the query already.
		if !waits {
			return
		}
		delete(r.boxReplies, number)
		reply(text)
	}
	r.callInWorld(boxesFunction, []any{selector, properties}, func(value any, err error) {
		if err != nil {
			answer(refusalReply(err.Error()))
			return
		}
		text, isText := value.(string)
		if !isText {
			answer(refusalReply("box query returned a value that is not JSON text"))
			return
		}
		answer(text)
	})
}

// callInWorld calls the function declaration with arguments in the isolated world of the script of the region in the main frame, and
// gives done its value or its refusal: Page.getFrameTree names the main frame, Page.createIsolatedWorld answers the execution context
// of the world of the script in it, which Chromium creates once for each frame and name, and Runtime.callFunctionOn calls the function
// there.
func (r *documentRegion) callInWorld(function string, arguments []any, done func(value any, err error)) {
	call := func(method string, params any, answered func(string)) {
		text, err := json.Marshal(params)
		if err == nil {
			err = r.callDevTools("", method, string(text), func(result string, err error) {
				if err != nil {
					done(nil, err)
					return
				}
				answered(result)
			})
		}
		if err != nil {
			done(nil, err)
		}
	}
	call("Page.getFrameTree", struct{}{}, func(result string) {
		var tree struct {
			FrameTree struct {
				Frame struct {
					ID string `json:"id"`
				} `json:"frame"`
			} `json:"frameTree"`
		}
		if err := json.Unmarshal([]byte(result), &tree); err != nil || tree.FrameTree.Frame.ID == "" {
			done(nil, fmt.Errorf("Page.getFrameTree answered no main frame: %s", result))
			return
		}
		call("Page.createIsolatedWorld", map[string]string{"frameId": tree.FrameTree.Frame.ID, "worldName": regionWorld}, func(result string) {
			var world struct {
				ExecutionContextID *int `json:"executionContextId"`
			}
			if err := json.Unmarshal([]byte(result), &world); err != nil || world.ExecutionContextID == nil {
				done(nil, fmt.Errorf("Page.createIsolatedWorld answered no execution context: %s", result))
				return
			}
			values := make([]map[string]any, len(arguments))
			for index, argument := range arguments {
				values[index] = map[string]any{"value": argument}
			}
			call("Runtime.callFunctionOn", map[string]any{
				"functionDeclaration": function,
				"executionContextId":  *world.ExecutionContextID,
				"arguments":           values,
				"returnByValue":       true,
				"awaitPromise":        true,
			}, func(result string) {
				var called struct {
					Result struct {
						Value any `json:"value"`
					} `json:"result"`
					ExceptionDetails *struct {
						Text      string `json:"text"`
						Exception *struct {
							Description string `json:"description"`
						} `json:"exception"`
					} `json:"exceptionDetails"`
				}
				if err := json.Unmarshal([]byte(result), &called); err != nil {
					done(nil, fmt.Errorf("Runtime.callFunctionOn answered no result: %s", result))
					return
				}
				if details := called.ExceptionDetails; details != nil {
					text := details.Text
					if details.Exception != nil && details.Exception.Description != "" {
						text = details.Exception.Description
					}
					done(nil, errors.New(text))
					return
				}
				done(called.Result.Value, nil)
			})
		})
	})
}

// DocumentInteractionState answers an empty interaction state for an open region, because WebView2 serializes no session history
// (docs/spec/native-surfaces.md#document-regions-on-windows); ok is false for a closed region.
func (implementation) DocumentInteractionState(document unsafe.Pointer) (string, bool) {
	return "", documentRegionOf(document) != nil
}

// RestoreDocument restores the empty interaction state, the state that a region on Windows answers, without a change, and refuses
// another value, because WebView2 restores no session history (docs/spec/native-surfaces.md#document-regions-on-windows).
func (implementation) RestoreDocument(document unsafe.Pointer, state string) error {
	switch {
	case documentRegionOf(document) == nil:
		return errors.New("the document region is closed")
	case state != "":
		return errors.New("a document region on Windows restores no interactionState, because WebView2 restores no session history")
	}
	return nil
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
	r.clearBlur()
	for len(r.covers) > 0 {
		r.uncover(r.covers[0])
	}
	for _, receiver := range r.receivers {
		comCall(receiver.receiver, devToolsReceiverRemove, uintptr(receiver.token))
		comCall(receiver.receiver, slotRelease)
	}
	r.receivers = nil
	r.binaries, r.binaryTotal = nil, 0
	// A box query answers once: the close answers each one that waits, and an answer of WebView2 after the close finds no reply.
	for number, reply := range r.boxReplies {
		delete(r.boxReplies, number)
		reply(regionClosedReply)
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
	answer := r.answer(request, address, owner, path)
	if err := r.respond(args, answer); err != nil {
		reportRegion(fmt.Errorf("the response to %s: %w", address, err))
	}
}

// answer returns the answer to the request of address at the local host of owner with its path: the core root of a view, the binary
// path, or a file of the plugin.
func (r *documentRegion) answer(request uintptr, address, owner, path string) resourceAnswer {
	view := r.options.Channel != ""
	if view && owner == coreHost {
		return r.answerCore(path)
	}
	if path == binaryUploadPath || strings.HasPrefix(path, binaryDownloadPrefix) {
		return r.answerBinary(request, address, owner, path)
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

// regionStreams is the state of the element and request streams of a region (docs/spec/native-surfaces.md#document-streams): which
// stream is on, whether the script of the current document reported that it is ready, whether the element tree changed since the last
// snapshot, whether a snapshot is being taken and whether a new document replaced the document of that snapshot, the seq of the last
// snapshot sent and the seq of the snapshot that waits for its acknowledgement, 0 for none.
type regionStreams struct {
	elementsOn, requestsOn, ready, dirty, taking, replaced bool
	lastSeq, unacknowledged                                uint64
}

// The functions of the script of the region that the region calls in its isolated world.
const (
	streamFunction   = `function (name, on) { return soksakStream(name, on); }`
	snapshotFunction = `function (seq) { return soksakSnapshot(seq); }`
)

// streamReported takes a stream report of the script of the region: its document is ready, its element tree changed, or a batch of
// request entries.
func (r *documentRegion) streamReported(ready, changed bool, requests *string) {
	if ready {
		r.streams.ready = true
		r.applyStream("elements")
		r.applyStream("requests")
	}
	if changed {
		r.streams.dirty = true
		r.takeSnapshot()
	}
	if requests != nil && r.streams.requestsOn {
		r.sendStream("requests", *requests)
	}
}

// sendStream gives {"stream": name, "message": message} to the stream receiver of an open region. message is the JSON text that the
// script of the document made, so its members keep the order that the script gives them.
func (r *documentRegion) sendStream(name, message string) {
	if !r.closed && r.stream != nil {
		r.stream(`{"stream":"` + name + `","message":` + message + `}`)
	}
}

// applyStream tells the script of the current document whether the stream is on. Before the script is ready there is nothing to tell;
// its ready report applies the streams.
func (r *documentRegion) applyStream(name string) {
	if r.closed || !r.streams.ready {
		return
	}
	on := r.streams.elementsOn
	if name == "requests" {
		on = r.streams.requestsOn
	}
	step := name + " off"
	if on {
		step = name + " on"
	}
	r.callInWorld(streamFunction, []any{name, on}, func(_ any, err error) {
		if err != nil && !r.closed {
			logError("document stream", fmt.Sprintf("%s: %v", step, err))
		}
	})
}

// takeSnapshot takes a snapshot of the element tree when the stream is on, the tree changed and no snapshot is unacknowledged, so the
// walk runs once per acknowledged snapshot and not once per change.
func (r *documentRegion) takeSnapshot() {
	s := &r.streams
	if r.closed || !s.ready || !s.elementsOn || !s.dirty || s.unacknowledged != 0 || s.taking {
		return
	}
	s.taking, s.dirty = true, false
	seq := s.lastSeq + 1
	r.callInWorld(snapshotFunction, []any{seq}, func(value any, err error) { r.snapshotTaken(seq, value, err) })
}

// snapshotTaken sends the snapshot seq. A snapshot of a document that a new document replaced meanwhile, or of a stream that turned
// off, is dropped, and a change of the new document that came while it was taken takes its own snapshot.
func (r *documentRegion) snapshotTaken(seq uint64, value any, err error) {
	s := &r.streams
	s.taking = false
	if r.closed {
		return
	}
	if !s.elementsOn || !s.ready || s.replaced {
		s.replaced = false
		r.takeSnapshot()
		return
	}
	message, isText := value.(string)
	if err == nil && !isText {
		err = errors.New("the result is not a JSON text")
	}
	if err != nil {
		logError("document stream", fmt.Sprintf("elements snapshot: %v", err))
		return
	}
	s.lastSeq, s.unacknowledged = seq, seq
	r.sendStream("elements", message)
}

// streamsReplaced follows the commit of a main frame document, which replaces the earlier one: each stream that is on sends reset, an
// unacknowledged snapshot is dropped, and the script of the new document asks for its streams again when it is ready.
func (r *documentRegion) streamsReplaced() {
	s := &r.streams
	s.replaced = s.taking
	s.ready, s.dirty, s.unacknowledged = false, false, 0
	if s.elementsOn {
		r.sendStream("elements", `{"type":"reset"}`)
	}
	if s.requestsOn {
		r.sendStream("requests", `{"type":"reset"}`)
	}
}

// SetDocumentStream receives the stream messages of the document as {"stream", "message"}.
func (implementation) SetDocumentStream(document unsafe.Pointer, stream func(value string)) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the stream receiver names no document region")
	}
	region.stream = stream
	return nil
}

// SetDocumentStreamOn turns the stream elements or requests on or off. It returns false for another stream or a closed document.
func (implementation) SetDocumentStreamOn(document unsafe.Pointer, stream string, on bool) bool {
	region := documentRegionOf(document)
	if region == nil {
		return false
	}
	s := &region.streams
	switch stream {
	case "elements":
		if s.elementsOn == on {
			return true
		}
		s.elementsOn, s.dirty, s.unacknowledged = on, false, 0
	case "requests":
		if s.requestsOn == on {
			return true
		}
		s.requestsOn = on
	default:
		return false
	}
	region.applyStream(stream)
	return true
}

// AckDocumentStream acknowledges the element snapshot seq. An acknowledgement of a snapshot sent before a reset releases nothing; one
// of a seq that was never sent is refused with a record, and a closed document refuses every one.
func (implementation) AckDocumentStream(document unsafe.Pointer, seq uint64) bool {
	region := documentRegionOf(document)
	if region == nil {
		return false
	}
	s := &region.streams
	if seq == 0 || seq > s.lastSeq {
		logError("document stream", fmt.Sprintf("the elements snapshot %d of %s is not sent", seq, region.committedOrNone()))
		return false
	}
	if seq != s.unacknowledged {
		return true
	}
	s.unacknowledged = 0
	region.takeSnapshot()
	return true
}
