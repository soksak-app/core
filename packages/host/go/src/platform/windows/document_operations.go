//go:build windows

package windows

// The history, zoom and appearance operations of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows).

import (
	"errors"
	"fmt"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// The vtable slots of the operations (WebView2.h).
const (
	// ICoreWebView2Controller.
	controllerPutZoomFactor = 8

	// ICoreWebView2.
	webviewExecuteScript = 29
	webviewReload        = 31
	webviewGoBack        = 40
	webviewGoForward     = 41
	webviewStop          = 43
)

// documentCore returns the web view of the controller of region with a reference for the caller, or 0 before the controller arrives.
func documentCore(region *documentRegion) (uintptr, error) {
	documentRegions.Lock()
	controller := region.controller
	documentRegions.Unlock()
	if controller == 0 {
		return 0, nil
	}
	var core uintptr
	if result := comCall(controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failedResult(result) || core == 0 {
		return 0, resultError("document web view", result)
	}
	return core, nil
}

// goDocument runs the step of go that the state of document allows for action and offset, and returns whether it ran; a region whose
// controller has not arrived has loaded nothing, so its state allows only stop, which then has nothing to stop.
func goDocument(document unsafe.Pointer, action, offset int) (bool, error) {
	region, err := regionOf(pointerWindow(document), "document history")
	if err != nil {
		return false, err
	}
	documentRegions.Lock()
	step, allowed := region.state.step(action, offset)
	documentRegions.Unlock()
	if !allowed {
		return false, nil
	}
	core, err := documentCore(region)
	if err != nil || core == 0 {
		return step.kind == stepStop && err == nil, err
	}
	defer comCall(core, slotRelease)
	var result uintptr
	switch step.kind {
	case stepBack:
		result = comCall(core, webviewGoBack)
	case stepForward:
		result = comCall(core, webviewGoForward)
	case stepReload:
		result = comCall(core, webviewReload)
	case stepStop:
		result = comCall(core, webviewStop)
	case stepEntry:
		script, err := sys.UTF16PtrFromString(step.script())
		if err != nil {
			return false, err
		}
		handler := newHandler(handlerVtables().valued, func(result, _ uintptr) {
			if failedResult(result) {
				reportDocument(resultError("document history entry", result))
			}
		})
		defer comCall(handler, slotRelease)
		result = comCall(core, webviewExecuteScript, uintptr(unsafe.Pointer(script)), handler)
	case stepVisit:
		documentRegions.Lock()
		url, ok := region.state.visit(step.target)
		documentRegions.Unlock()
		if !ok {
			return false, nil
		}
		address, err := sys.UTF16PtrFromString(url)
		if err != nil {
			return false, err
		}
		result = comCall(core, webviewNavigate, uintptr(unsafe.Pointer(address)))
	}
	if failedResult(result) {
		return false, resultError("document history", result)
	}
	return true, nil
}

// GoDocument runs action of the history of document and returns whether it ran; a refusal writes its reason to standard error.
func (implementation) GoDocument(document unsafe.Pointer, action, offset int) bool {
	ran, err := goDocument(document, action, offset)
	if err != nil {
		reportDocument(err)
		return false
	}
	return ran
}

// putZoom sets the zoom factor of controller; the double goes by value in the convention of the architecture.
func putZoom(controller uintptr, zoom float64) error {
	result, err := comCallDouble(controller, controllerPutZoomFactor, zoom)
	if err != nil {
		return err
	}
	if failedResult(result) {
		return resultError("document zoom", result)
	}
	return nil
}

// zoomDocument sets the zoom factor of document and returns true, or false for a factor that is not finite and positive; a region
// whose controller has not arrived applies it when the controller arrives.
func zoomDocument(document unsafe.Pointer, zoom float64) (bool, error) {
	region, err := regionOf(pointerWindow(document), "document zoom")
	if err != nil {
		return false, err
	}
	factor, ok := zoomFactor(zoom)
	if !ok {
		return false, nil
	}
	documentRegions.Lock()
	region.zoom = factor
	controller := region.controller
	documentRegions.Unlock()
	if controller == 0 {
		return true, nil
	}
	if err := putZoom(controller, factor); err != nil {
		return true, err
	}
	return true, captureDocument(pointerWindow(document), region)
}

// ZoomDocument sets the zoom factor of document and returns whether it took it; a refusal writes its reason to standard error.
func (implementation) ZoomDocument(document unsafe.Pointer, zoom float64) bool {
	zoomed, err := zoomDocument(document, zoom)
	if err != nil {
		reportDocument(err)
		return false
	}
	return zoomed
}

// applyDocumentScheme sets the preferred color scheme of the profile of core to dark or light.
func applyDocumentScheme(core uintptr, dark bool) error {
	core13, err := queryInterface(core, &iidWebview13, "ICoreWebView2_13")
	if err != nil {
		return fmt.Errorf("document profile: %w", err)
	}
	defer comCall(core13, slotRelease)
	var profile uintptr
	if result := comCall(core13, webview13GetProfile, uintptr(unsafe.Pointer(&profile))); failedResult(result) || profile == 0 {
		return resultError("document profile", result)
	}
	defer comCall(profile, slotRelease)
	scheme := uintptr(colorSchemeLight)
	if dark {
		scheme = colorSchemeDark
	}
	if result := comCall(profile, profilePutPreferredColorScheme, scheme); failedResult(result) {
		return resultError("document color scheme", result)
	}
	return nil
}

// setDocumentAppearance sets the dark or light appearance of document through the color scheme of its profile; a region whose
// controller has not arrived applies it when the controller arrives.
func setDocumentAppearance(document unsafe.Pointer, dark bool) error {
	region, err := regionOf(pointerWindow(document), "document appearance")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	region.dark, region.hasAppearance = dark, true
	documentRegions.Unlock()
	core, err := documentCore(region)
	if err != nil || core == 0 {
		return err
	}
	defer comCall(core, slotRelease)
	return applyDocumentScheme(core, dark)
}

// SetDocumentAppearance sets the appearance of document; a refusal writes its reason to standard error.
func (implementation) SetDocumentAppearance(document unsafe.Pointer, dark bool) {
	if err := setDocumentAppearance(document, dark); err != nil {
		reportDocument(err)
	}
}

// DocumentInteractionState returns the interactionState of document (documentState.interactionState), and false for a handle that
// names no region, such as a closed one.
func (implementation) DocumentInteractionState(document unsafe.Pointer) (string, bool) {
	documentRegions.Lock()
	defer documentRegions.Unlock()
	region := documentRegions.of[pointerWindow(document)]
	if region == nil {
		return "", false
	}
	return region.state.interactionState(), true
}

// RestoreDocument restores the interactionState into document, which has loaded nothing, reports the restored state and loads the
// address of its current entry, also when the controller arrives later; the error is the refusal of the restore
// (docs/spec/native-surfaces.md#document-regions-on-windows).
func (implementation) RestoreDocument(document unsafe.Pointer, state string) error {
	documentRegions.Lock()
	region := documentRegions.of[pointerWindow(document)]
	if region == nil {
		documentRegions.Unlock()
		return errors.New("the document region is closed")
	}
	if region.pending != "" {
		documentRegions.Unlock()
		return errors.New(restoreLoaded)
	}
	url, refusal := region.state.restore(state)
	restored := region.state.json()
	documentRegions.Unlock()
	if refusal != "" {
		return errors.New(refusal)
	}
	region.changed(restored)
	return navigateDocument(region, url)
}
