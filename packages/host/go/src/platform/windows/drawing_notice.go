//go:build windows

package windows

// The drawing notice of the main page on Windows (docs/spec/native-surfaces.md#drawing-presentation). WebView2 has no script message
// handler of WebKit, so the page posts the notice as the web message {surfaceDrawn: ticket} from the animation frame of the rendering
// update that shows the drawing of the preparation ticket (postDrawingNotice of packages/workbench/host-calls.js), and the platform
// receives it from the WebMessageReceived of the main web view. The wait of a ticket ends at the presentation of the main page that
// follows its notice. The frameworks receive the same message, which is a JSON object and no text, so the text channel of their host
// calls does not take it.

import (
	"encoding/json"
	"errors"
	"fmt"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// The vtable slots of the web messages of a WebView2 (WebView2.h).
const (
	webviewAddWebMessageReceived      = 34
	webviewRemoveWebMessageReceived   = 35
	webMessageArgsGetWebMessageAsJSON = 4
)

// drawnTicket returns the ticket of the drawing notice that the JSON of a web message names, and false for a message of another kind,
// which belongs to the framework.
func drawnTicket(message string) (uint64, bool) {
	var notice struct {
		SurfaceDrawn *uint64 `json:"surfaceDrawn"`
	}
	if err := json.Unmarshal([]byte(message), &notice); err != nil || notice.SurfaceDrawn == nil {
		return 0, false
	}
	return *notice.SurfaceDrawn, true
}

// watchMessages subscribes to the web messages of the web view, which WebView2 raises on the UI thread.
func (v *nativeWebview) watchMessages() error {
	handler := newHandler(handlerVtables().valued, func(_, args uintptr) {
		var text uintptr
		if result := comCall(args, webMessageArgsGetWebMessageAsJSON, uintptr(unsafe.Pointer(&text))); failedResult(result) {
			return
		}
		message := wideAt(text)
		// default: CoTaskMemFree returns nothing and sets no error.
		procCoTaskMemFree.Call(text)
		// silent: a web message that is no drawing notice belongs to the framework, which receives it through its own subscription.
		if ticket, ok := drawnTicket(sys.UTF16ToString(message)); ok {
			v.noticeDrawn(ticket)
		}
	})
	var token int64
	if result := comCall(v.core, webviewAddWebMessageReceived, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError("add_WebMessageReceived", result)
	}
	v.messages, v.messagesToken = handler, token
	return nil
}

// noticeDrawn records the drawing notice of ticket, marks the open layout transaction of ticket (layout.go) and starts the presentation
// waits of the ticket that wait for it.
func (v *nativeWebview) noticeDrawn(ticket uint64) {
	layoutDrawnNoticed(v.window, ticket)
	webviewsMu.Lock()
	waiting := v.drawnWaits[ticket]
	delete(v.drawnWaits, ticket)
	if waiting == nil {
		if v.drawn == nil {
			v.drawn = map[uint64]bool{}
		}
		v.drawn[ticket] = true
	}
	webviewsMu.Unlock()
	for _, done := range waiting {
		v.presentDrawn(done)
	}
}

// afterDrawn calls done after the presentation that follows the drawing notice of ticket, at once when the notice arrived before.
func (v *nativeWebview) afterDrawn(ticket uint64, done func(error)) {
	webviewsMu.Lock()
	noticed := v.drawn[ticket]
	if noticed {
		// The notices of earlier tickets belong to presentations that the host no longer asks for.
		for earlier := range v.drawn {
			if earlier <= ticket {
				delete(v.drawn, earlier)
			}
		}
	} else {
		if v.drawnWaits == nil {
			v.drawnWaits = map[uint64][]func(error){}
		}
		v.drawnWaits[ticket] = append(v.drawnWaits[ticket], done)
	}
	webviewsMu.Unlock()
	if noticed {
		v.presentDrawn(done)
	}
}

// presentDrawn waits for the presentation of the main page that follows a drawing notice.
func (v *nativeWebview) presentDrawn(done func(error)) {
	if err := v.present(done); err != nil {
		done(fmt.Errorf("drawing presentation: %w", err))
	}
}

// endDrawnWaits ends the waits of the web view, whose window closed, with their failure.
func (v *nativeWebview) endDrawnWaits() {
	webviewsMu.Lock()
	waits := v.drawnWaits
	v.drawnWaits = nil
	webviewsMu.Unlock()
	for _, waiting := range waits {
		for _, done := range waiting {
			done(errors.New("the window closed before the drawing presented"))
		}
	}
}
