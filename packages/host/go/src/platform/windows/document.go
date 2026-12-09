//go:build windows

package windows

// The document regions of the surface hosts (docs/spec/native-surfaces.md#document-regions-on-windows), and the core root and the
// view import map of the views (docs/spec/plugin-processes.md, rule 4). A document region is a hidden child window of the class
// soksak-document in its surface host, whose handle is the region, with a WebView2 controller of windowed hosting in it that arrives
// in a later turn. The application sets the core root and the import map at its start; the core root answers only the requests of a
// view, with the plugin of its view configuration, and the import map goes into the page of a view. Windows creates no view yet, so the
// platform stores both for the resource request handler of the WebView2 of a view. Call the region functions on the UI thread, which
// owns the windows and the COM objects of WebView2.

import (
	"errors"
	"fmt"
	"math"
	"os"
	"strings"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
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

// SetViewImportMap sets the view import map that the page of each view receives.
func (implementation) SetViewImportMap(text string) error {
	coreRoot.Lock()
	defer coreRoot.Unlock()
	coreRoot.importMap = &text
	return nil
}

// documentClass is the class of the document windows.
const documentClass = "soksak-document"

var procGetParent = user32.NewProc("GetParent")

// documentRegion is one document region: its ICoreWebView2Controller once it arrived (0 before), the address, the zoom factor (0 for
// none) and the appearance that it applies when the controller arrives, whether its background is enabled with the count of its
// stills, which drops a still that a later one replaced, whether a still covers it, its state and the receiver of its state, the plugin of
// its surface with its installed folder, which the soksak scheme serves, whether it is a view, to which the scheme also serves the core
// root, whether the world of its script exists (it loads nothing
// before), the channel of that script with the context of its world, the receivers of the channel, and its binary store, which goes
// with the region.
type documentRegion struct {
	controller    uintptr
	pending       string
	zoom          float64
	dark          bool
	hasAppearance bool
	blurred       bool
	stilled       bool
	capture       uint64
	state         *documentState
	changed       func(string)
	plugin        string
	folder        string
	view          bool
	opened        bool
	channel       documentChannel
	world         worldContext
	message       func(string)
	stream        func(string)
	event         func(string)
	binaries      binaryStore
}

// documentEnvironment is the WebView2 environment of one data store directory: the environment once it arrived, or the regions that
// wait for it.
type documentEnvironment struct {
	environment uintptr
	waiting     []uintptr
}

var documentRegions = struct {
	sync.Mutex
	of           map[uintptr]*documentRegion
	environments map[string]*documentEnvironment
}{of: map[uintptr]*documentRegion{}, environments: map[string]*documentEnvironment{}}

// regionOf returns the region of document, or an error that names what for a handle that names no region, such as a closed region.
func regionOf(document uintptr, what string) (*documentRegion, error) {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	if region := documentRegions.of[document]; region != nil {
		return region, nil
	}
	return nil, fmt.Errorf("%s: %#x is no document region", what, document)
}

// reportDocument writes the failure of a document operation without an error result to standard error.
func reportDocument(err error) {
	fmt.Fprintf(os.Stderr, "document region: %v\n", err)
}

// registerDocumentClass registers the class of the document windows once.
var registerDocumentClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(documentClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(documentProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", documentClass, err)
	}
	return nil
})

// documentProc is the window procedure of a document window: the controller covers the client area at each size, and the destruction of
// the window, by its close or with its surface host, closes the controller and forgets the region.
func documentProc(window, message, wParam, lParam uintptr) uintptr {
	switch message {
	case wmSize:
		if region, err := regionOf(window, "document bounds"); err == nil {
			if err := fitDocument(window, region); err != nil {
				reportDocument(err)
			}
			if err := refreshDocumentStill(window, region); err != nil {
				reportDocument(err)
			}
			if err := raiseDocumentMarker(window); err != nil {
				reportDocument(err)
			}
		}
	case wmNcDestroy:
		documentRegions.Lock()
		region := documentRegions.of[window]
		delete(documentRegions.of, window)
		documentRegions.Unlock()
		if region != nil && region.controller != 0 {
			if result := comCall(region.controller, controllerClose); failedResult(result) {
				reportDocument(resultError("document controller close", result))
			}
			comCall(region.controller, slotRelease)
			region.controller = 0
		}
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// fitDocument sets the bounds of the controller of region to the client area of its window.
func fitDocument(window uintptr, region *documentRegion) error {
	if region.controller == 0 {
		return nil
	}
	var client rect
	if read, _, err := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); read == 0 {
		return fmt.Errorf("document client area: %w", err)
	}
	// put_Bounds takes RECT by value, in the convention of the architecture.
	if result := comCallRect(region.controller, controllerPutBounds, client); failedResult(result) {
		return resultError("document bounds", result)
	}
	return nil
}

// reportDocumentFailure reports failure as the error of the state of document, when the region still exists.
func reportDocumentFailure(document uintptr, failure error) {
	if region, err := regionOf(document, "document creation"); err == nil {
		region.changed(failedDocumentState(failure.Error()))
	}
}

// CreateDocument creates a hidden document region in the surface host surface, whose WebView2 arrives in a later turn in the
// environment of the data store directory of options. A view (options with a channel) is not made on Windows yet.
func (implementation) CreateDocument(surface unsafe.Pointer, options platform.DocumentOptions, changed func(string)) (unsafe.Pointer, error) {
	if options.Channel != "" {
		return nil, errors.New("document view: a view is not implemented on windows")
	}
	host, err := surfaceOf(surface, "document region")
	if err != nil {
		return nil, err
	}
	if err := registerDocumentClass(); err != nil {
		return nil, fmt.Errorf("document region: %w", err)
	}
	name, err := sys.UTF16PtrFromString(documentClass)
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("document region module: %w", err)
	}
	created, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), 0, wsChild|wsClipChildren|wsClipSiblings, 0, 0, 0, 0,
		host.window, 0, instance, 0)
	if created == 0 {
		return nil, fmt.Errorf("document region creation: %w", err)
	}
	documentRegions.Lock()
	documentRegions.of[created] = &documentRegion{state: newDocumentState(), changed: changed, plugin: options.Plugin,
		folder: options.Folder, view: options.Channel != ""}
	documentRegions.Unlock()
	if err := askController(options.Directory, created); err != nil {
		reportDocumentFailure(created, err)
	}
	return windowPointer(created), nil
}

// askController asks for the controller of document in the environment of directory, which is created at the first region of the
// directory.
func askController(directory string, document uintptr) error {
	documentRegions.Lock()
	entry := documentRegions.environments[directory]
	if entry == nil {
		documentRegions.environments[directory] = &documentEnvironment{waiting: []uintptr{document}}
		documentRegions.Unlock()
		return createDocumentEnvironment(directory)
	}
	if entry.environment == 0 {
		entry.waiting = append(entry.waiting, document)
		documentRegions.Unlock()
		return nil
	}
	environment := entry.environment
	documentRegions.Unlock()
	return createController(environment, document)
}

// createDocumentEnvironment creates the environment of directory and hands it to the regions that wait for it; a failure fails each.
func createDocumentEnvironment(directory string) error {
	err := newEnvironment(directory, func(result, environment uintptr) {
		documentRegions.Lock()
		entry := documentRegions.environments[directory]
		delete(documentRegions.environments, directory)
		var waiting []uintptr
		if entry != nil {
			waiting = entry.waiting
		}
		ready := !failedResult(result) && environment != 0
		if ready {
			// COM lends the environment for the call; the host keeps it for the regions of the directory.
			comCall(environment, slotAddRef)
			documentRegions.environments[directory] = &documentEnvironment{environment: environment}
		}
		documentRegions.Unlock()
		for _, document := range waiting {
			var err error
			switch {
			case failedResult(result):
				err = resultError("document environment", result)
			case environment == 0:
				err = errors.New("document environment: WebView2 gave no environment")
			default:
				err = createController(environment, document)
			}
			if err != nil {
				reportDocumentFailure(document, err)
			}
		}
	})
	if err != nil {
		documentRegions.Lock()
		delete(documentRegions.environments, directory)
		documentRegions.Unlock()
		return fmt.Errorf("document environment: %w", err)
	}
	return nil
}

// createController creates the controller of document in environment. A controller that arrives for a closed region is closed at once.
func createController(environment, document uintptr) error {
	handler := newHandler(handlerVtables().valued, func(result, controller uintptr) {
		switch {
		case failedResult(result):
			reportDocumentFailure(document, resultError("document controller", result))
			return
		case controller == 0:
			reportDocumentFailure(document, errors.New("document controller: WebView2 gave no controller"))
			return
		}
		region, err := regionOf(document, "document controller")
		if err != nil {
			// The region closed before its controller arrived.
			comCall(controller, controllerClose)
			return
		}
		// COM lends the controller for the call; the region keeps it until its window is destroyed.
		comCall(controller, slotAddRef)
		if err := adoptController(document, region, controller); err != nil {
			reportDocumentFailure(document, err)
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(environment, environmentCreateController, document, handler); failedResult(result) {
		return resultError("document controller", result)
	}
	return nil
}

// adoptController keeps the arrived controller of region: it covers the window, is visible while the window is, reports the state of
// its navigations, and loads the address that waits.
func adoptController(document uintptr, region *documentRegion, controller uintptr) error {
	if err := showWebView(document, region, controller); err != nil {
		return err
	}
	var core uintptr
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failedResult(result) || core == 0 {
		return resultError("document web view", result)
	}
	documentRegions.Lock()
	zoom, dark, hasAppearance := region.zoom, region.dark, region.hasAppearance
	documentRegions.Unlock()
	watched := watchDocument(document, core)
	if watched == nil {
		watched = serveScheme(document, core)
	}
	if watched == nil && zoom != 0 {
		watched = putZoom(controller, zoom)
	}
	if watched == nil && hasAppearance {
		watched = applyDocumentScheme(core, dark)
	}
	comCall(core, slotRelease)
	if watched != nil {
		return watched
	}
	documentRegions.Lock()
	region.controller = controller
	documentRegions.Unlock()
	if err := fitDocument(document, region); err != nil {
		return err
	}
	if err := captureDocument(document, region); err != nil {
		return err
	}
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failedResult(result) || core == 0 {
		return resultError("document web view", result)
	}
	defer comCall(core, slotRelease)
	return openWorld(document, core, func() {
		documentRegions.Lock()
		region.opened = true
		pending := region.pending
		region.pending = ""
		documentRegions.Unlock()
		if pending == "" {
			return
		}
		if err := navigateDocument(region, pending); err != nil {
			reportDocumentFailure(document, err)
		}
	})
}

// navigateDocument navigates the controller of region to url, or keeps url until the controller arrived and the world of its script
// exists.
func navigateDocument(region *documentRegion, url string) error {
	documentRegions.Lock()
	controller := region.controller
	if !region.opened {
		controller = 0
	}
	if controller == 0 {
		region.pending = url
	}
	documentRegions.Unlock()
	if controller == 0 {
		return nil
	}
	var core uintptr
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failedResult(result) || core == 0 {
		return resultError("document web view", result)
	}
	defer comCall(core, slotRelease)
	address, err := sys.UTF16PtrFromString(url)
	if err != nil {
		return err
	}
	if result := comCall(core, webviewNavigate, uintptr(unsafe.Pointer(address))); failedResult(result) {
		return resultError("document navigation", result)
	}
	return nil
}

// schemeOf returns the scheme of url in lower case, or "" for a text without a scheme.
func schemeOf(url string) string {
	scheme, _, found := strings.Cut(url, ":")
	if !found || scheme == "" {
		return ""
	}
	for index, character := range scheme {
		letter := character >= 'a' && character <= 'z' || character >= 'A' && character <= 'Z'
		if !letter && (index == 0 || !(character >= '0' && character <= '9' || character == '+' || character == '-' || character == '.')) {
			return ""
		}
	}
	return strings.ToLower(scheme)
}

// loadDocument loads an http, https, file or soksak address in document and returns true; another scheme returns false.
func loadDocument(document unsafe.Pointer, url string) (bool, error) {
	region, err := regionOf(pointerWindow(document), "document navigation")
	if err != nil {
		return false, err
	}
	if !documentLoads(url) {
		return false, nil
	}
	return true, navigateDocument(region, url)
}

// documentLoads is whether url is an http, https, file or soksak address, which a region loads.
func documentLoads(url string) bool {
	switch schemeOf(url) {
	case "http", "https", "file", documentScheme:
		return true
	}
	return false
}

// LoadDocument loads url in document and returns whether it loaded; a refusal writes its reason to standard error.
func (implementation) LoadDocument(document unsafe.Pointer, url string) bool {
	loaded, err := loadDocument(document, url)
	if err != nil {
		reportDocument(err)
		return false
	}
	return loaded
}

// placeDocument places document at its CSS pixel insets from the edges of the client area of its surface host, each edge rounded to the
// nearest pixel, and shows it when visible and it has an area; the controller is visible with it.
func placeDocument(document unsafe.Pointer, left, top, right, bottom float64, visible bool) error {
	window := pointerWindow(document)
	region, err := regionOf(window, "document placement")
	if err != nil {
		return err
	}
	host, _, err := procGetParent.Call(window)
	if host == 0 {
		return fmt.Errorf("document surface host: %w", err)
	}
	var client rect
	if read, _, err := procGetClientRect.Call(host, uintptr(unsafe.Pointer(&client))); read == 0 {
		return fmt.Errorf("document host area: %w", err)
	}
	// default: GetDpiForWindow answers 0 for an invalid window and sets no error; 0 is refused below.
	dpi, _, _ := procGetDpiForWindow.Call(window)
	if dpi == 0 {
		return fmt.Errorf("document placement: the region %#x has no DPI", window)
	}
	scale := float64(dpi) / 96
	edges := rect{left: int32(math.Round(left * scale)), top: int32(math.Round(top * scale)),
		right: client.right - int32(math.Round(right*scale)), bottom: client.bottom - int32(math.Round(bottom*scale))}
	shown := visible && edges.right > edges.left && edges.bottom > edges.top
	width, height := max(edges.right-edges.left, 0), max(edges.bottom-edges.top, 0)
	if placed, _, err := procSetWindowPos.Call(window, 0, uintptr(edges.left), uintptr(edges.top), uintptr(width), uintptr(height),
		swpNoZOrder|swpNoActivate); placed == 0 {
		return fmt.Errorf("document placement: %w", err)
	}
	command := uintptr(swHide)
	if shown {
		command = swShowNA
	}
	procShowWindow.Call(window, command)
	documentRegions.Lock()
	controller := region.controller
	documentRegions.Unlock()
	return showWebView(window, region, controller)
}

// webViewShown is whether the web view of the region of window shows: while its window is shown and no still covers it. The browser
// window of a windowed WebView2 is a child that this host does not create, and a sibling above it covers it only when that child clips
// its siblings (WS_CLIPSIBLINGS), which WebView2 does not promise; a web view with IsVisible FALSE is not rendered, so hiding it leaves
// the still the only painter of the region.
func webViewShown(window uintptr, region *documentRegion) bool {
	// default: IsWindowVisible answers only the flag and sets no error.
	visible, _, _ := procIsWindowVisible.Call(window)
	documentRegions.Lock()
	stilled := region.stilled
	documentRegions.Unlock()
	return visible != 0 && !stilled
}

// showWebView sets the visibility of controller, the controller of the region of window or 0 before it arrived, to webViewShown.
func showWebView(window uintptr, region *documentRegion, controller uintptr) error {
	if controller == 0 {
		return nil
	}
	flag := uintptr(0)
	if webViewShown(window, region) {
		flag = 1
	}
	if result := comCall(controller, controllerPutIsVisible, flag); failedResult(result) {
		return resultError("document visibility", result)
	}
	return nil
}

// PlaceDocument places document at its insets; a refusal writes its reason to standard error.
func (implementation) PlaceDocument(document unsafe.Pointer, left, top, right, bottom float64, visible bool) {
	if err := placeDocument(document, left, top, right, bottom, visible); err != nil {
		reportDocument(err)
	}
}

// closeDocument closes document: the destruction of its window closes its controller and forgets it.
func closeDocument(document unsafe.Pointer) error {
	window := pointerWindow(document)
	if _, err := regionOf(window, "document removal"); err != nil {
		return err
	}
	if destroyed, _, err := procDestroyWindow.Call(window); destroyed == 0 {
		return fmt.Errorf("document removal: %w", err)
	}
	return nil
}

// CloseDocument closes document; a refusal writes its reason to standard error.
func (implementation) CloseDocument(document unsafe.Pointer) {
	if err := closeDocument(document); err != nil {
		reportDocument(err)
	}
}
