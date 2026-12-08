//go:build windows

package windows

// The view channel of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows). WebView2 has no script
// message handler, so a view defines the handler sok-view of window.webkit.messageHandlers in the page world of its main frame over
// the web message of WebView2, and gives each web message of the main frame to its message receiver. The end of the process of the
// page ends the page of the region and calls the end receiver of a view, and an unresponsive process gives the responsiveness
// receiver false until the page answers an evaluation again. A document script runs in the page world of each main frame document.

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"unicode/utf8"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// viewHandlerScript defines the handler sok-view in the page world of the main frame, before the channel script of the view that
// follows it in the same block. A frame document posts no message to the view, as on the other systems, where the handler belongs to
// the main frame.
const viewHandlerScript = `if (window.top === window) {
  const webview = window.chrome.webview;
  const handler = Object.freeze({ postMessage: (value) => webview.postMessage(value) });
  Object.defineProperty(window, "webkit", { value: Object.freeze({ messageHandlers: Object.freeze({ "sok-view": handler }) }) });
`

// renderProcessUnresponsive is COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE.
const renderProcessUnresponsive = 2

// watchViewChannel adds the handler and the channel script of a view to each main frame document of the page world and subscribes to
// its web messages. A document region without a channel has no view channel.
func (r *documentRegion) watchViewChannel() error {
	if r.options.Channel == "" {
		return nil
	}
	if err := r.subscribe("add_WebMessageReceived", webviewAddWebMessageReceived, r.webMessage); err != nil {
		return err
	}
	script, err := json.Marshal(map[string]string{"source": viewHandlerScript + r.options.Channel + "\n}\n"})
	if err != nil {
		return err
	}
	if err := r.devTools("Page.enable", "{}", nil); err != nil {
		return err
	}
	return r.devTools("Page.addScriptToEvaluateOnNewDocument", string(script), nil)
}

// webMessage gives a web message of the main frame to the view message receiver as {"message": <value>}, or the reason that it
// cannot be read as {"error": <reason>}.
func (r *documentRegion) webMessage(args uintptr) {
	text := `{"error":"the view channel message is not JSON"}`
	var value uintptr
	if result := comCall(args, webMessageArgsGetWebMessageAsJSON, uintptr(unsafe.Pointer(&value))); !failedResult(result) && value != 0 {
		text = `{"message":` + sys.UTF16ToString(wideAt(value)) + `}`
		// default: CoTaskMemFree returns nothing and sets no error.
		procCoTaskMemFree.Call(value)
	}
	if r.viewMessage == nil {
		logError("document view", "view channel message without a receiver")
		return
	}
	r.viewMessage(text)
}

// processFailed ends the page of the region when its process or the browser process ended, and gives the view responsiveness
// receiver false when the process of the page stopped answering. A process that WebView2 starts again by itself changes nothing.
func (r *documentRegion) processFailed(args uintptr) {
	var kind int32
	if result := comCall(args, processFailedArgsGetKind, uintptr(unsafe.Pointer(&kind))); failedResult(result) {
		reportRegion(resultError("ProcessFailedKind", result))
		return
	}
	switch {
	case kind == renderProcessUnresponsive:
		r.becameUnresponsive()
	case processFailureOf(kind) == pageEnded:
		r.pageEnded()
	default:
		logInfo("document view", fmt.Sprintf("process failure %d: %s", kind, r.committedOrNone()))
	}
}

// pageEnded records the end of the process of the page, clears the committed document, reports the failure in the state and calls
// the view end receiver.
func (r *documentRegion) pageEnded() {
	address, err := r.readText("get_Source", webviewGetSource)
	if err != nil {
		reportRegion(err)
	}
	if address == "" {
		address = "(no address)"
	}
	logError("document view", "web content process terminated: "+address)
	r.committedAddress = ""
	failure := "the web content process ended"
	r.state.Error, r.state.Loading = &failure, false
	r.send()
	if r.viewEnded != nil {
		r.viewEnded()
	}
}

// becameUnresponsive gives the view responsiveness receiver false once and evaluates an empty expression in the page. WebView2
// reports no return of the process, and the process answers the evaluation once it handles its work again, so the answer gives the
// receiver true.
func (r *documentRegion) becameUnresponsive() {
	if r.unresponsive {
		return
	}
	r.unresponsive = true
	if r.viewResponsiveness != nil {
		r.viewResponsiveness(false)
	}
	if err := r.devTools("Runtime.evaluate", `{"expression":""}`, func(string) { r.answersAgain() }); err != nil {
		reportRegion(err)
	}
}

// answersAgain gives the view responsiveness receiver true after the process of the page answered.
func (r *documentRegion) answersAgain() {
	r.unresponsive = false
	if r.viewResponsiveness != nil {
		r.viewResponsiveness(true)
	}
}

// AddDocumentScript adds a script that runs in the page world at the start of each main frame document of the region that loads from
// now on, before any page script. A script that comes before the controller waits for it and is added before the region navigates.
func (implementation) AddDocumentScript(document unsafe.Pointer, source string) error {
	if strings.IndexByte(source, 0) >= 0 {
		return errors.New("the document script holds a NUL character")
	}
	if !utf8.ValidString(source) {
		return errors.New("the document script is not UTF-8")
	}
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the document script names no document region")
	}
	if region.core == 0 {
		region.documentScripts = append(region.documentScripts, source)
		return nil
	}
	return region.addDocumentScript(source)
}

// addDocumentScript adds source in the page world of each new document. WebView2 runs the script in each frame document of the page,
// so the source runs in a block that only the main frame enters, as the user script of the other systems runs in the top frame.
func (r *documentRegion) addDocumentScript(source string) error {
	script, err := json.Marshal(map[string]string{"source": "if (window.top === window) {\n" + source + "\n}\n"})
	if err != nil {
		return err
	}
	if err := r.devTools("Page.enable", "{}", nil); err != nil {
		return err
	}
	return r.devTools("Page.addScriptToEvaluateOnNewDocument", string(script), nil)
}

// addDocumentScripts adds the document scripts that the host added before the controller came.
func (r *documentRegion) addDocumentScripts() error {
	for _, source := range r.documentScripts {
		if err := r.addDocumentScript(source); err != nil {
			return err
		}
	}
	r.documentScripts = nil
	return nil
}

// SetViewMessage receives {"message": value} for each message of the sok-view handler of the main frame of a view.
func (implementation) SetViewMessage(document unsafe.Pointer, message func(value string)) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the view message receiver names no document region")
	}
	region.viewMessage = message
	return nil
}

// SetViewEnded receives the end of the process of the page of a view.
func (implementation) SetViewEnded(document unsafe.Pointer, ended func()) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the view end receiver names no document region")
	}
	region.viewEnded = ended
	return nil
}

// SetViewResponsiveness receives the responsiveness notices of a view.
func (implementation) SetViewResponsiveness(document unsafe.Pointer, responsiveness func(responsive bool)) error {
	region := documentRegionOf(document)
	if region == nil {
		return errors.New("the view responsiveness receiver names no document region")
	}
	region.viewResponsiveness = responsiveness
	return nil
}
