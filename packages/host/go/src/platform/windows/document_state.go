//go:build windows

package windows

// The state of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows): the fields of the state of the other
// systems, kept from the navigation events of the WebView2 of a region, and the history that the host keeps because WebView2 exposes
// no back-forward list.

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"math"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// The vtable slots of the navigation events of a document region (WebView2.h).
const (
	// ICoreWebView2.
	webviewGetSource               = 4
	webviewAddNavigationStarting   = 7
	webviewAddContentLoading       = 9
	webviewAddSourceChanged        = 11
	webviewAddHistoryChanged       = 13
	webviewGetCanGoBack            = 38
	webviewGetCanGoForward         = 39
	webviewAddDocumentTitleChanged = 46
	webviewGetDocumentTitle        = 48

	// ICoreWebView2NavigationStartingEventArgs.
	navigationStartingArgsGetNavigationID = 9

	// ICoreWebView2NavigationCompletedEventArgs.
	navigationCompletedArgsGetIsSuccess      = 3
	navigationCompletedArgsGetWebErrorStatus = 4
	navigationCompletedArgsGetNavigationID   = 5
)

// historyEntry is one entry of the history that the host keeps.
type historyEntry struct {
	URL   string `json:"url"`
	Title string `json:"title"`
}

// documentState is the state of a document region and the navigation id of its last started navigation (valid once hasNavigation is true).
type documentState struct {
	url, title              string
	loading                 bool
	progress                float64
	canGoBack, canGoForward bool
	failure                 *string
	navigations, navigation uint64
	hasNavigation           bool
	entries                 []historyEntry
	index                   int
	scrollX, scrollY        float64
	link                    string
}

// newDocumentState is the state before the first load: nothing loaded and an empty history at index -1.
func newDocumentState() *documentState {
	return &documentState{entries: []historyEntry{}, index: -1}
}

// started is a navigation start with id; a new id starts a navigation and returns true, the id of the last one (a redirect) false.
func (s *documentState) started(id uint64) bool {
	if s.hasNavigation && s.navigation == id {
		return false
	}
	s.hasNavigation, s.navigation = true, id
	s.navigations++
	s.loading, s.progress, s.failure = true, 0.1, nil
	return true
}

// contentLoading records that the content of the started navigation began to load.
func (s *documentState) contentLoading() {
	if s.loading {
		s.progress = 0.5
	}
}

// completed is the completion of navigation id with its success and its web error status; only the last started navigation ends the
// load.
func (s *documentState) completed(id uint64, success bool, status int32) bool {
	if !s.hasNavigation || s.navigation != id {
		return false
	}
	s.loading, s.progress, s.failure = false, 1, nil
	if !success {
		failure := fmt.Sprintf("navigation failed: web error status %d", status)
		s.failure = &failure
	}
	return true
}

// source records the address of the document.
func (s *documentState) source(url string) { s.url = url }

// titled records the title of the document, which is also the title of the current history entry.
func (s *documentState) titled(title string) {
	s.title = title
	if s.index >= 0 && s.index < len(s.entries) {
		s.entries[s.index].Title = title
	}
}

// history moves the history to url with title, with whether the web view can go back and forward: a step back, a step forward, the
// current entry, or a new entry after the current one.
func (s *documentState) history(url, title string, back, forward bool) {
	s.canGoBack, s.canGoForward = back, forward
	at := func(index int) bool { return index >= 0 && index < len(s.entries) && s.entries[index].URL == url }
	switch {
	case forward && at(s.index-1):
		s.index--
	case back && at(s.index+1):
		s.index++
	case !at(s.index):
		s.entries = append(s.entries[:s.index+1], historyEntry{URL: url, Title: title})
		s.index = len(s.entries) - 1
	}
	s.entries[s.index].Title = title
}

// scrolled takes the scroll position that the script of the main frame reported; true when it changed.
func (s *documentState) scrolled(x, y float64) bool {
	if s.scrollX == x && s.scrollY == y {
		return false
	}
	s.scrollX, s.scrollY = x, y
	return true
}

// pointed takes the link under the pointer that the script of the main frame reported, empty for none; true when it changed.
func (s *documentState) pointed(link string) bool {
	if s.link == link {
		return false
	}
	s.link = link
	return true
}

// interactionState is the base64 of the JSON of the kept history, and empty before its first entry, which a restore could not load
// (docs/spec/native-surfaces.md#document-regions-on-windows).
func (s *documentState) interactionState() string {
	if s.index < 0 {
		return ""
	}
	// default: entries of strings and an index always marshal.
	text, _ := json.Marshal(map[string]any{"entries": s.entries, "index": s.index})
	return base64.StdEncoding.EncodeToString(text)
}

// json is the state as the JSON of the other systems; scroll and link come from the script of the region.
func (s *documentState) json() string {
	// default: a map of strings, numbers, flags and entries always marshals.
	text, _ := json.Marshal(map[string]any{
		"url": s.url, "title": s.title, "loading": s.loading, "progress": s.progress, "canGoBack": s.canGoBack,
		"canGoForward": s.canGoForward, "error": s.failure, "scroll": map[string]any{"x": s.scrollX, "y": s.scrollY},
		"history": map[string]any{"entries": s.entries, "index": s.index}, "link": s.link, "navigations": s.navigations,
	})
	return string(text)
}

// failedDocumentState is the state of a region that reports failure before any document: the state before the first load with it.
func failedDocumentState(failure string) string {
	state := newDocumentState()
	state.failure = &failure
	return state.json()
}

// reportState applies change to the state of document and reports the state when change returns true; a closed region reports
// nothing.
func reportState(document uintptr, change func(*documentState) bool) {
	region, err := regionOf(document, "document state")
	if err != nil {
		return
	}
	documentRegions.Lock()
	changed := change(region.state)
	state := region.state.json()
	documentRegions.Unlock()
	if changed {
		region.changed(state)
	}
}

// comText reads a string property of WebView2 at slot of object, which hands out a string that the caller frees.
func comText(object uintptr, slot int) (string, bool) {
	var text uintptr
	if result := comCall(object, slot, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return "", false
	}
	value := wideAt(text)
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	return sys.UTF16ToString(value), true
}

// comFlag reads a BOOL property of WebView2 at slot of object.
func comFlag(object uintptr, slot int) (bool, bool) {
	var flag int32
	if result := comCall(object, slot, uintptr(unsafe.Pointer(&flag))); failedResult(result) {
		return false, false
	}
	return flag != 0, true
}

// watchDocument subscribes the state of document to the navigation events of core, which WebView2 raises on the UI thread. The close
// of the controller ends the subscriptions.
func watchDocument(document, core uintptr) error {
	subscribe := func(slot int, name string, event func(sender, args uintptr)) error {
		handler := newHandler(handlerVtables().valued, event)
		defer comCall(handler, slotRelease)
		var token int64
		if result := comCall(core, slot, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
			return resultError(name, result)
		}
		return nil
	}
	starting := func(_, args uintptr) {
		var id uint64
		if result := comCall(args, navigationStartingArgsGetNavigationID, uintptr(unsafe.Pointer(&id))); failedResult(result) {
			logError("document state", resultError("NavigationId", result).Error())
			return
		}
		reportState(document, func(state *documentState) bool { return state.started(id) })
	}
	content := func(_, _ uintptr) {
		reportState(document, func(state *documentState) bool { state.contentLoading(); return true })
		changeChannel(document, (*documentChannel).committed)
	}
	completed := func(_, args uintptr) {
		var id uint64
		var status int32
		success, read := comFlag(args, navigationCompletedArgsGetIsSuccess)
		if !read || failedResult(comCall(args, navigationCompletedArgsGetNavigationID, uintptr(unsafe.Pointer(&id)))) ||
			failedResult(comCall(args, navigationCompletedArgsGetWebErrorStatus, uintptr(unsafe.Pointer(&status)))) {
			logError("document state", "the completion of a navigation could not be read")
			return
		}
		reportState(document, func(state *documentState) bool { return state.completed(id, success, status) })
	}
	source := func(sender, _ uintptr) {
		if url, read := comText(sender, webviewGetSource); read {
			reportState(document, func(state *documentState) bool { state.source(url); return true })
		}
	}
	title := func(sender, _ uintptr) {
		if text, read := comText(sender, webviewGetDocumentTitle); read {
			reportState(document, func(state *documentState) bool { state.titled(text); return true })
		}
	}
	history := func(sender, _ uintptr) {
		url, sourceRead := comText(sender, webviewGetSource)
		text, titleRead := comText(sender, webviewGetDocumentTitle)
		back, backRead := comFlag(sender, webviewGetCanGoBack)
		forward, forwardRead := comFlag(sender, webviewGetCanGoForward)
		if !sourceRead || !titleRead || !backRead || !forwardRead {
			logError("document state", "the history of a navigation could not be read")
			return
		}
		reportState(document, func(state *documentState) bool { state.history(url, text, back, forward); return true })
	}
	for _, event := range []struct {
		slot   int
		name   string
		handle func(sender, args uintptr)
	}{
		{webviewAddNavigationStarting, "add_NavigationStarting", starting},
		{webviewAddContentLoading, "add_ContentLoading", content},
		{webviewAddNavigationCompleted, "add_NavigationCompleted", completed},
		{webviewAddSourceChanged, "add_SourceChanged", source},
		{webviewAddDocumentTitleChanged, "add_DocumentTitleChanged", title},
		{webviewAddHistoryChanged, "add_HistoryChanged", history},
	} {
		if err := subscribe(event.slot, event.name, event.handle); err != nil {
			return fmt.Errorf("document state: %w", err)
		}
	}
	return nil
}

// The kinds of a step of go (docs/spec/native-surfaces.md#document-regions-on-windows).
const (
	stepBack = iota + 1
	stepForward
	stepReload
	stepStop
	stepEntry
)

// historyStep is a step of go: its kind, and for an entry the offset from the current entry.
type historyStep struct {
	kind   int
	offset int
}

// script is the script that loads an entry: WebView2 has no call that loads an entry of its list.
func (s historyStep) script() string {
	if s.kind != stepEntry {
		return ""
	}
	return fmt.Sprintf("history.go(%d)", s.offset)
}

// step is the step that go runs for action (back 0, forward 1, reload 2, stop 3, entry 4) and offset, and false when the state does
// not allow it: back and forward as the web view can go, reload with an address, stop always, and an entry other than the current one
// inside the kept history.
func (s *documentState) step(action, offset int) (historyStep, bool) {
	allowed := map[int]bool{0: s.canGoBack, 1: s.canGoForward, 2: s.url != "", 3: true}
	kinds := map[int]int{0: stepBack, 1: stepForward, 2: stepReload, 3: stepStop}
	if action == 4 {
		target := s.index + offset
		if offset != 0 && s.index >= 0 && target >= 0 && target < len(s.entries) {
			return historyStep{kind: stepEntry, offset: offset}, true
		}
		return historyStep{}, false
	}
	if !allowed[action] {
		return historyStep{}, false
	}
	return historyStep{kind: kinds[action]}, true
}

// zoomFactor is the zoom factor of a value: a finite positive number, and false for another value.
func zoomFactor(zoom float64) (float64, bool) {
	if math.IsNaN(zoom) || math.IsInf(zoom, 0) || zoom <= 0 {
		return 0, false
	}
	return zoom, true
}
