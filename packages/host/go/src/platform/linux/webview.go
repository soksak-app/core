//go:build linux

package linux

// The file drop of the main web view and the keyboard of the workbench (host_api_webview.h).

import (
	"errors"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	windowFileDrop             func(main unsafe.Pointer, context uintptr) bool
	mainSpWindowFocusWorkbench func(window uintptr)
	mainSpWindowKeysDecided    func(window uintptr)
	mainSpWindowKeysPageEnded  func(window uintptr)
	mainSpWindowModalHold      func(window uintptr)
	mainSpWindowModalHoldEnd   func(window uintptr)
)

func init() {
	bind("windowFileDrop", &windowFileDrop)
	bind("main_sp_window_focus_workbench", &mainSpWindowFocusWorkbench)
	bind("main_sp_window_keys_decided", &mainSpWindowKeysDecided)
	bind("main_sp_window_keys_page_ended", &mainSpWindowKeysPageEnded)
	bind("main_sp_window_modal_hold", &mainSpWindowModalHold)
	bind("main_sp_window_modal_hold_end", &mainSpWindowModalHoldEnd)
}

// FileDrop gives the JSON of the files dropped on the main web view to dropped; the library delivers them through the host callback
// file_dropped and releases dropped through file_drop_released.
func (implementation) FileDrop(main unsafe.Pointer, dropped func(json string)) error {
	handle := handles.NewHandle(dropped)
	if !windowFileDrop(main, uintptr(handle)) {
		handle.Delete()
		return errors.New("the main web view has no window for file drops")
	}
	return nil
}

// fileDropped is the callback file_dropped: it gives the JSON of the dropped files to the receiver of the context.
func fileDropped(context uintptr, json *byte) {
	handles.Handle(context).Value().(func(string))(goString(json))
}

// fileDropReleased is the callback file_drop_released: it deletes the receiver of the context.
func fileDropReleased(context uintptr) {
	handles.Handle(context).Delete()
}

// FocusWorkbench gives the keyboard of window to the workbench, or records the move while a modal holds the keyboard.
func (implementation) FocusWorkbench(window platform.Window) {
	mainSpWindowFocusWorkbench(uintptr(window))
}

// KeysDecided gives the keys of window that waited for the decision of its workbench.
func (implementation) KeysDecided(window platform.Window) {
	mainSpWindowKeysDecided(uintptr(window))
}

// KeysPageEnded gives the keys of window that waited for the decision of its workbench, which ended with its page.
func (implementation) KeysPageEnded(window platform.Window) {
	mainSpWindowKeysPageEnded(uintptr(window))
}

// ModalHold lets the keys of window wait for its modal.
func (implementation) ModalHold(window platform.Window) {
	mainSpWindowModalHold(uintptr(window))
}

// ModalHoldEnd ends the wait of the keys of window for its modal.
func (implementation) ModalHoldEnd(window platform.Window) {
	mainSpWindowModalHoldEnd(uintptr(window))
}
