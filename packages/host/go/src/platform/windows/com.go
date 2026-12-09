//go:build windows

package windows

import (
	"fmt"
	"runtime"
	"sync"
	"syscall"
	"unsafe"
)

// The vtable slots of the COM interfaces that this package calls (WebView2.h).
const (
	slotQueryInterface = 0
	slotAddRef         = 1
	slotRelease        = 2

	// ICoreWebView2Controller2.
	controller2PutDefaultBackgroundColor = 27

	// ICoreWebView2Controller4.
	controller4PutAllowExternalDrop = 37

	// ICoreWebView2_13.
	webview13GetProfile = 105

	// ICoreWebView2Profile.
	profilePutPreferredColorScheme = 9

	// ICoreWebView2Controller.
	controllerGetIsVisible = 3
	controllerGetBounds    = 5
	controllerMoveFocus    = 12

	// ICoreWebView2.
	webviewAddNavigationCompleted     = 15
	webviewRemoveNavigationCompleted  = 16
	webviewAddProcessFailed           = 25
	webviewRemoveProcessFailed        = 26
	webviewCallDevToolsProtocolMethod = 36

	// ICoreWebView2ProcessFailedEventArgs.
	processFailedArgsGetKind = 3

	// ICoreWebView2_2 and ICoreWebView2_20.
	webview2GetEnvironment = 67
	webview20GetFrameId    = 121

	// ICoreWebView2Environment8 and ICoreWebView2Environment13.
	environment8AddProcessInfosChanged    = 16
	environment8RemoveProcessInfosChanged = 17
	environment13GetProcessExtendedInfos  = 25

	// ICoreWebView2ProcessExtendedInfoCollection, ICoreWebView2ProcessExtendedInfo and ICoreWebView2ProcessInfo.
	processInfosGetCount                   = 3
	processInfosGetValueAtIndex            = 4
	processExtendedInfoGetProcessInfo      = 3
	processExtendedInfoGetAssociatedFrames = 4
	processInfoGetProcessId                = 3
	processInfoGetKind                     = 4

	// ICoreWebView2FrameInfoCollection, ICoreWebView2FrameInfoCollectionIterator and ICoreWebView2FrameInfo2.
	frameInfosGetIterator   = 3
	frameIteratorHasCurrent = 3
	frameIteratorGetCurrent = 4
	frameIteratorMoveNext   = 5
	frameInfo2GetFrameId    = 6
)

// errorInvalidStateResult is HRESULT_FROM_WIN32(ERROR_INVALID_STATE), the answer of WebView2 for a call that the state of the web view
// does not allow, such as the main frame of a web view that closed.
const errorInvalidStateResult = 0x8007139F

// processKindRenderer is COREWEBVIEW2_PROCESS_KIND_RENDERER, the kind of a process that runs the pages of frames.
const processKindRenderer = 1

var procRtlMoveMemory = kernel32.NewProc("RtlMoveMemory")

// readAddress reads the address-sized value at address. The address is memory of COM and not of Go, so Go never turns it into a
// pointer: the system copies the value into a variable of Go.
func readAddress(address uintptr) uintptr {
	var value uintptr
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&value)), address, unsafe.Sizeof(value))
	return value
}

// writeAddress writes value at address, which is memory of COM and not of Go, through a copy of the system.
func writeAddress(address, value uintptr) {
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(address, uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value))
}

// comCall calls slot of the vtable of object. An argument that converts a pointer to a uintptr in the call moves its object to the heap,
// as for a call of a procedure of the system, because a callback of COM into Go may grow and move the stack of the caller during the
// call, and an address of the old stack is no longer the object.
//
//go:uintptrescapes
func comCall(object uintptr, slot int, args ...uintptr) uintptr {
	vtable := readAddress(object)
	method := readAddress(vtable + uintptr(slot)*unsafe.Sizeof(uintptr(0)))
	all := append([]uintptr{object}, args...)
	// default: a COM method reports its failure in the HRESULT that it returns, which every caller checks, not through GetLastError.
	result, _, _ := syscall.SyscallN(method, all...)
	return result
}

// rectArguments are the arguments of a RECT passed by value on architecture, and false when the architecture passes the address of a
// copy instead. x64 passes a structure of 16 bytes as the address of a copy; arm64 passes it in two registers, the first holding left
// and top and the second right and bottom; x86 passes its four fields on the stack.
func rectArguments(architecture string, value rect) ([]uintptr, bool) {
	switch architecture {
	case "arm64":
		low := uint64(uint32(value.left)) | uint64(uint32(value.top))<<32
		high := uint64(uint32(value.right)) | uint64(uint32(value.bottom))<<32
		return []uintptr{uintptr(low), uintptr(high)}, true
	case "386":
		return []uintptr{uintptr(value.left), uintptr(value.top), uintptr(value.right), uintptr(value.bottom)}, true
	}
	return nil, false
}

// comCallRect calls slot of the vtable of object with a RECT argument passed by value in the convention of the process architecture.
func comCallRect(object uintptr, slot int, value rect) uintptr {
	if values, byValue := rectArguments(runtime.GOARCH, value); byValue {
		return comCall(object, slot, values...)
	}
	copied := value
	return comCall(object, slot, uintptr(unsafe.Pointer(&copied)))
}

// failedResult tells whether an HRESULT is a failure.
func failedResult(result uintptr) bool { return int32(uint32(result)) < 0 }

// resultError names the failure of an HRESULT.
func resultError(name string, result uintptr) error {
	return fmt.Errorf("%s: HRESULT %#08x", name, uint32(result))
}

// completionHandler is a COM object that receives one completion. handlers keeps it for as long as COM holds it, because COM holds an
// address that the collector does not see.
type completionHandler struct {
	vtable *[4]uintptr
	refs   int32
	invoke func(result, value uintptr)
}

var (
	handlersMu sync.Mutex
	handlers   = map[uintptr]*completionHandler{}

	handlerVtables = sync.OnceValue(func() struct{ valued, plain *[4]uintptr } {
		release := syscall.NewCallback(func(this uintptr) uintptr {
			handlersMu.Lock()
			defer handlersMu.Unlock()
			handler := handlers[this]
			if handler == nil {
				return 0
			}
			handler.refs--
			if handler.refs == 0 {
				delete(handlers, this)
			}
			return uintptr(handler.refs)
		})
		addRef := syscall.NewCallback(func(this uintptr) uintptr {
			handlersMu.Lock()
			defer handlersMu.Unlock()
			handler := handlers[this]
			if handler == nil {
				return 0
			}
			handler.refs++
			return uintptr(handler.refs)
		})
		// WebView2 asks a completion handler only for itself, and this object has no other interface to refuse.
		query := syscall.NewCallback(func(this, _, out uintptr) uintptr {
			handlersMu.Lock()
			defer handlersMu.Unlock()
			if handler := handlers[this]; handler != nil {
				handler.refs++
			}
			writeAddress(out, this)
			return 0
		})
		run := func(this, result, value uintptr) uintptr {
			handlersMu.Lock()
			handler := handlers[this]
			handlersMu.Unlock()
			if handler != nil {
				handler.invoke(result, value)
			}
			return 0
		}
		return struct{ valued, plain *[4]uintptr }{
			valued: &[4]uintptr{query, addRef, release, syscall.NewCallback(func(this, result, value uintptr) uintptr { return run(this, result, value) })},
			plain:  &[4]uintptr{query, addRef, release, syscall.NewCallback(func(this, result uintptr) uintptr { return run(this, result, 0) })},
		}
	})
)

// newHandler returns the address of a COM object with vtable, which holds one reference for the caller.
func newHandler(vtable *[4]uintptr, invoke func(result, value uintptr)) uintptr {
	handler := &completionHandler{vtable: vtable, refs: 1, invoke: invoke}
	address := uintptr(unsafe.Pointer(handler))
	handlersMu.Lock()
	handlers[address] = handler
	handlersMu.Unlock()
	return address
}

// The vtable slots of the document regions (WebView2.h).
const (
	// ICoreWebView2Environment.
	environmentCreateController = 3

	// ICoreWebView2Controller.
	controllerPutIsVisible    = 4
	controllerPutBounds       = 6
	controllerClose           = 24
	controllerGetCoreWebView2 = 25

	// ICoreWebView2.
	webviewNavigate = 5
)
