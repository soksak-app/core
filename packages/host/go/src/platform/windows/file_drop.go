//go:build windows

package windows

// The file drop of the main web view of a window on Windows.
//
// WebView2 takes a drop of files from another application into its page and gives the page no path of them. The platform therefore
// turns that capability of the web view off (AllowExternalDrop) and registers its own OLE drop target on the window of the main web
// view and on each descendant window of it in this process, as the drop target of the WebView2 lies in such a descendant window. OLE
// gives a drag to the target of the window under the pointer or of the nearest ancestor window with one, so each drag over the window
// reaches a target of the platform. A drag that offers file paths (CF_HDROP) is accepted as a copy, and its drop is delivered to the
// receiver of the host as {"urls":[...],"x":..,"y":..}, the form of the other systems; a drag that offers no file path is refused, so
// the pointer shows that the window takes no drop of it.

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"
	"unicode/utf16"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	shell32                  = sys.NewLazySystemDLL("shell32.dll")
	comctl32                 = sys.NewLazySystemDLL("comctl32.dll")
	procOleInitialize        = ole32.NewProc("OleInitialize")
	procRegisterDragDrop     = ole32.NewProc("RegisterDragDrop")
	procRevokeDragDrop       = ole32.NewProc("RevokeDragDrop")
	procReleaseStgMedium     = ole32.NewProc("ReleaseStgMedium")
	procDragQueryFileW       = shell32.NewProc("DragQueryFileW")
	procEnumChildWindows     = user32.NewProc("EnumChildWindows")
	procSetWindowSubclass    = comctl32.NewProc("SetWindowSubclass")
	procRemoveWindowSubclass = comctl32.NewProc("RemoveWindowSubclass")
	procDefSubclassProc      = comctl32.NewProc("DefSubclassProc")
)

// The values of OLE and of the shell that the file drop uses (oleidl.h, objidl.h, shellapi.h, winerror.h).
const (
	cfHdrop                = 15
	dvaspectContent        = 1
	tymedHGlobal           = 1
	dropEffectNone         = 0
	dropEffectCopy         = 1
	dragDropENotRegistered = 0x80040100
	// The answers of QueryGetData: S_OK and S_FALSE, and the DV_E_* codes for a format, medium, aspect or index that the data does
	// not offer.
	resultOK      = 0
	resultFalse   = 1
	dvEFormatEtc  = 0x80040064
	dvELindex     = 0x80040068
	dvETymed      = 0x80040069
	dvEClipFormat = 0x8004006A
	dvEDvAspect   = 0x8004006B
	wmDestroy     = 0x0002
	// fileDropSubclass is the identifier of the subclass procedure that ends the file drop of a window at its destruction.
	fileDropSubclass = 0x736f6b64

	// The vtable slots of IDataObject.
	dataObjectGetData      = 3
	dataObjectQueryGetData = 5
)

// The interfaces of a drop target and the controller interface that holds the drop setting of a WebView2.
var (
	iidDropTarget  = sys.GUID{Data1: 0x00000122, Data2: 0x0000, Data3: 0x0000, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
	iidController4 = sys.GUID{Data1: 0x97d418d5, Data2: 0xa426, Data3: 0x4e49, Data4: [8]byte{0xa1, 0x51, 0xe1, 0xa1, 0x0f, 0x32, 0x7d, 0x9e}}
)

// formatEtc is a FORMATETC of OLE, and stgMedium a STGMEDIUM.
type formatEtc struct {
	format uint16
	target uintptr
	aspect uint32
	index  int32
	tymed  uint32
}

type stgMedium struct {
	tymed           uint32
	handle          uintptr
	unknownReleaser uintptr
}

// fileDrop is the file drop of one window: its receiver and the windows on which the platform registered a drop target.
type fileDrop struct {
	receive    func(json string)
	registered []uintptr
	targets    []*dropTarget
}

var fileDrops = struct {
	sync.Mutex
	of map[uintptr]*fileDrop
}{of: map[uintptr]*fileDrop{}}

// FileDrop delivers each drop of files on the window of the main web view main, the ICoreWebView2Controller of a registered main web
// view, to dropped. A second call for the same window replaces the receiver. Call it on the UI thread, whose OLE apartment takes the
// drops.
func (implementation) FileDrop(main unsafe.Pointer, dropped func(json string)) error {
	view, err := mainWebviewByController(main)
	if err != nil {
		return fmt.Errorf("file drop: %w", err)
	}
	if err := view.setAllowExternalDrop(false); err != nil {
		return fmt.Errorf("file drop: %w", err)
	}
	if err := startFileDrop(view.window, view.bounds, dropped); err != nil {
		return fmt.Errorf("file drop: %w", err)
	}
	return nil
}

// mainWebviewByController returns the registered main web view whose ICoreWebView2Controller is controller.
func mainWebviewByController(controller unsafe.Pointer) (*nativeWebview, error) {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	for _, view := range webviews {
		if view.main && view.controllerPointer == controller {
			return view, nil
		}
	}
	return nil, fmt.Errorf("the web view %p is no registered main web view", controller)
}

// setAllowExternalDrop turns the drop of the WebView2 on or off.
func (v *nativeWebview) setAllowExternalDrop(allowed bool) error {
	controller, err := queryInterface(v.controller, &iidController4, "ICoreWebView2Controller4")
	if err != nil {
		return err
	}
	defer comCall(controller, slotRelease)
	value := uintptr(0)
	if allowed {
		value = 1
	}
	if result := comCall(controller, controller4PutAllowExternalDrop, value); failedResult(result) {
		return resultError("put_AllowExternalDrop", result)
	}
	return nil
}

// bounds returns the frame of the web view in the client coordinates of its window, in the pixels of the screen.
func (v *nativeWebview) bounds() (rect, error) {
	var frame rect
	if result := comCall(v.controller, controllerGetBounds, uintptr(unsafe.Pointer(&frame))); failedResult(result) {
		return rect{}, resultError("get_Bounds", result)
	}
	return frame, nil
}

// startFileDrop registers a drop target of the platform on window and each descendant window of it in this process and delivers each
// drop to receive, at the point of the page whose frame in the client area of window bounds reads.
func startFileDrop(window uintptr, bounds func() (rect, error), receive func(string)) error {
	if err := startThreadOLE(); err != nil {
		return err
	}
	endFileDrop(window)
	drop := &fileDrop{receive: receive}
	if err := drop.register(window, bounds, window); err != nil {
		return fmt.Errorf("the window %#x takes no drop target: %w", window, err)
	}
	children, err := descendantWindows(window)
	if err != nil {
		drop.end()
		return err
	}
	for _, child := range children {
		if err := drop.register(window, bounds, child); err != nil {
			drop.end()
			return fmt.Errorf("the window %#x takes no drop target: %w", child, err)
		}
	}
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(window, fileDropDestroyed(), fileDropSubclass, 0); done == 0 {
		drop.end()
		return fmt.Errorf("the window %#x was not subclassed", window)
	}
	fileDrops.Lock()
	fileDrops.of[window] = drop
	fileDrops.Unlock()
	return nil
}

// register registers a new target of the drop of window as the drop target of each in place of the target that each had.
func (d *fileDrop) register(window uintptr, bounds func() (rect, error), each uintptr) error {
	target := newDropTarget(window, bounds, d)
	// A window that has no target of its own refuses its revoke, which leaves nothing to revoke.
	// default: RevokeDragDrop reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procRevokeDragDrop.Call(each); failedResult(result) && uint32(result) != dragDropENotRegistered {
		target.release()
		return resultError("RevokeDragDrop", result)
	}
	// default: RegisterDragDrop reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procRegisterDragDrop.Call(each, target.address()); failedResult(result) {
		target.release()
		return resultError("RegisterDragDrop", result)
	}
	d.registered = append(d.registered, each)
	d.targets = append(d.targets, target)
	return nil
}

// oleThreads holds the threads on which startThreadOLE started OLE.
var oleThreads = struct {
	sync.Mutex
	of map[uint32]bool
}{of: map[uint32]bool{}}

// startThreadOLE starts OLE on the calling thread once. RegisterDragDrop answers E_OUTOFMEMORY on a thread that started COM without
// OLE, as a framework may start only the apartment that WebView2 requires. OLE stays for the life of the thread, which runs the windows
// whose targets it holds; a thread on which the framework started OLE before answers S_FALSE, which counts as started.
func startThreadOLE() error {
	thread := sys.GetCurrentThreadId()
	oleThreads.Lock()
	defer oleThreads.Unlock()
	if oleThreads.of[thread] {
		return nil
	}
	// default: OleInitialize reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procOleInitialize.Call(0); failedResult(result) {
		return resultError("OleInitialize", result)
	}
	oleThreads.of[thread] = true
	return nil
}

// end revokes the targets of the drop and releases the reference of the platform to each target; the receiver is dropped with the
// drop, so a target that OLE still holds delivers nothing.
func (d *fileDrop) end() {
	for _, window := range d.registered {
		// A window that the system destroyed before its parent has no target left to revoke, which is the state that the revoke
		// asks for.
		// default: the revoke of a destroyed window fails, and that failure is the state that the end asks for.
		procRevokeDragDrop.Call(window)
	}
	for _, target := range d.targets {
		target.release()
	}
	fileDrops.Lock()
	d.receive = nil
	fileDrops.Unlock()
}

// endFileDrop ends the file drop of window.
func endFileDrop(window uintptr) {
	fileDrops.Lock()
	drop := fileDrops.of[window]
	delete(fileDrops.of, window)
	fileDrops.Unlock()
	if drop != nil {
		drop.end()
	}
}

// fileDropDestroyed is the subclass procedure of a window with a file drop: the destruction of the window ends the drop while its
// descendant windows still exist, because OLE keeps the target of a window that is destroyed without a revoke.
var fileDropDestroyed = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		if message == wmDestroy {
			endFileDrop(window)
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, fileDropSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// childWindows collects the windows of an enumeration of descendantWindows, which EnumChildWindows runs on the calling thread.
var childWindows struct {
	sync.Mutex
	found []uintptr
}

var addChildWindow = syscall.NewCallback(func(window, _ uintptr) uintptr {
	childWindows.found = append(childWindows.found, window)
	return 1
})

// descendantWindows returns the descendant windows of window that belong to this process, in the order of EnumChildWindows. A
// descendant window of another process, as a window of the WebView2 browser process, takes no drop target of this process; OLE gives
// a drag over it to the nearest ancestor window with a target.
func descendantWindows(window uintptr) ([]uintptr, error) {
	childWindows.Lock()
	childWindows.found = nil
	// default: EnumChildWindows answers no failure: its result is the value that the callback returned last.
	procEnumChildWindows.Call(window, addChildWindow, 0)
	found := childWindows.found
	childWindows.Unlock()
	own := sys.GetCurrentProcessId()
	owned := make([]uintptr, 0, len(found))
	for _, child := range found {
		var process uint32
		if _, err := sys.GetWindowThreadProcessId(sys.HWND(child), &process); err != nil {
			return nil, fmt.Errorf("the descendant window %#x has no process: %w", child, err)
		}
		if process == own {
			owned = append(owned, child)
		}
	}
	return owned, nil
}

// droppedPaths returns the file paths that the data object data offers, or nil when it offers none. The paths are read from the shell
// items of the data when it offers a shell item list, which names a path at any length, and otherwise from its CF_HDROP, which a
// program that offers no shell item list builds. File Explorer offers no CF_HDROP when a path holds 260 characters or more, and
// GetData of the CF_HDROP of a data object of SHCreateDataObject fails with ERROR_INSUFFICIENT_BUFFER for such a path, so the shell
// items come first. A read that fails is an error. A name of Windows is a sequence of UTF-16 code units that need not pair its
// surrogates, while a file URL of the page names text, which the hosts read back as a path; a name with a code unit without its pair
// is therefore refused with an error that names it, and no name is changed.
func droppedPaths(data uintptr) ([]string, error) {
	names, err := shellItemPaths(data)
	if err != nil {
		return nil, err
	}
	if names == nil {
		if names, err = hdropPaths(data); err != nil || names == nil {
			return nil, err
		}
	}
	paths := make([]string, 0, len(names))
	for _, name := range names {
		path, err := pathText(name)
		if err != nil {
			return nil, err
		}
		paths = append(paths, path)
	}
	return paths, nil
}

// pathText is the text of the UTF-16 name of a path, or an error that names the path when a code unit of it lacks its pair.
func pathText(name []uint16) (string, error) {
	for at := 0; at < len(name); at++ {
		unit := rune(name[at])
		switch {
		case unit >= 0xD800 && unit < 0xDC00 && at+1 < len(name) && name[at+1] >= 0xDC00 && name[at+1] < 0xE000:
			at++
		case unit >= 0xD800 && unit < 0xE000:
			return "", fmt.Errorf("the dropped path %s holds a UTF-16 code unit without its pair, which no file URL of the page names",
				string(utf16.Decode(name)))
		}
	}
	return string(utf16.Decode(name)), nil
}

// hdropPaths returns the names of the CF_HDROP of data, or nil when data offers none. QueryGetData answers S_OK for a format that
// GetData gives, and S_FALSE or a DV_E_* code for a format that the data does not offer; any other answer and a failed GetData are
// errors.
func hdropPaths(data uintptr) ([][]uint16, error) {
	format := formatEtc{format: cfHdrop, aspect: dvaspectContent, index: -1, tymed: tymedHGlobal}
	switch result := comCall(data, dataObjectQueryGetData, uintptr(unsafe.Pointer(&format))); uint32(result) {
	case resultOK:
	case resultFalse, dvEFormatEtc, dvETymed, dvEDvAspect, dvELindex, dvEClipFormat:
		return nil, nil
	default:
		return nil, resultError("QueryGetData", result)
	}
	var medium stgMedium
	if result := comCall(data, dataObjectGetData, uintptr(unsafe.Pointer(&format)), uintptr(unsafe.Pointer(&medium))); failedResult(result) {
		return nil, resultError("GetData", result)
	}
	// default: ReleaseStgMedium returns nothing and sets no error.
	defer procReleaseStgMedium.Call(uintptr(unsafe.Pointer(&medium)))
	// default: DragQueryFileW answers each count and length in its result and sets no error.
	count, _, _ := procDragQueryFileW.Call(medium.handle, 0xFFFFFFFF, 0, 0)
	paths := make([][]uint16, 0, count)
	for index := uintptr(0); index < count; index++ {
		// default: DragQueryFileW answers the length of the name in its result and sets no error.
		length, _, _ := procDragQueryFileW.Call(medium.handle, index, 0, 0)
		name := make([]uint16, length+1)
		// default: DragQueryFileW answers the length of the name that it copied in its result and sets no error.
		copied, _, _ := procDragQueryFileW.Call(medium.handle, index, uintptr(unsafe.Pointer(&name[0])), length+1)
		paths = append(paths, append([]uint16(nil), name[:copied]...))
	}
	if len(paths) == 0 {
		return nil, nil
	}
	return paths, nil
}

// The values of the shell items of a drop (shobjidl.h).
const (
	shellItemArrayGetCount      = 7
	shellItemArrayGetItemAt     = 8
	shellItemGetDisplayName     = 5
	sigdnDesktopAbsoluteParsing = 0x80028000
)

var (
	iidShellItemArray                        = sys.GUID{Data1: 0xb63ea76d, Data2: 0x1f85, Data3: 0x456f, Data4: [8]byte{0xa1, 0x9c, 0x48, 0x15, 0x9e, 0xfa, 0x85, 0x8b}}
	procSHCreateShellItemArrayFromDataObject = shell32.NewProc("SHCreateShellItemArrayFromDataObject")
	procCoTaskMemFree                        = ole32.NewProc("CoTaskMemFree")
)

// shellItemPaths returns the paths of the shell items of data, or nil when data holds no shell item. The path of an item is its parsing
// name relative to the desktop, read as its long path. The shell gives that name at its full length only to a process that is long-path
// aware (RtlAreLongPathsEnabled); to any other process it gives a path of more than 260 characters in a form of at most 260 characters,
// with the short (8.3) names of its folders, or, on a volume that keeps no short names, after the prefix \\?\. The Go runtime makes each
// Go process long-path aware at its start, while a Rust process is long-path aware only when its manifest declares it and the system
// setting LongPathsEnabled is on, which Windows leaves off; the read therefore takes the long path of each name, so both hosts deliver the
// same path in any process. An item that is no file of the file system, as a virtual item of the shell, has a parsing name that is no
// absolute path, which no file URL names, and its drag is refused with an error that names it, as a shell item array without items and a
// failed read are.
func shellItemPaths(data uintptr) ([][]uint16, error) {
	var items uintptr
	// Data that offers no shell item list answers one of the codes of a format that it does not offer, which leaves the drag without
	// files; any other failure is an error.
	// default: SHCreateShellItemArrayFromDataObject reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procSHCreateShellItemArrayFromDataObject.Call(data, uintptr(unsafe.Pointer(&iidShellItemArray)), uintptr(unsafe.Pointer(&items))); failedResult(result) {
		switch uint32(result) {
		case dvEFormatEtc, dvETymed, dvEDvAspect, dvELindex, dvEClipFormat:
			return nil, nil
		}
		return nil, resultError("SHCreateShellItemArrayFromDataObject", result)
	}
	defer comCall(items, slotRelease)
	var count uint32
	if result := comCall(items, shellItemArrayGetCount, uintptr(unsafe.Pointer(&count))); failedResult(result) {
		return nil, resultError("IShellItemArray::GetCount", result)
	}
	if count == 0 {
		return nil, errors.New("the dropped shell item array holds no item")
	}
	paths := make([][]uint16, 0, count)
	for index := uint32(0); index < count; index++ {
		path, err := shellItemPath(items, index)
		if err != nil {
			return nil, err
		}
		paths = append(paths, path)
	}
	return paths, nil
}

// shellItemPath returns the long path of the parsing name of the item at index of items, which must be an absolute path of the file
// system.
func shellItemPath(items uintptr, index uint32) ([]uint16, error) {
	var item uintptr
	if result := comCall(items, shellItemArrayGetItemAt, uintptr(index), uintptr(unsafe.Pointer(&item))); failedResult(result) {
		return nil, resultError("IShellItemArray::GetItemAt", result)
	}
	defer comCall(item, slotRelease)
	var name uintptr
	if result := comCall(item, shellItemGetDisplayName, sigdnDesktopAbsoluteParsing, uintptr(unsafe.Pointer(&name))); failedResult(result) {
		return nil, resultError("IShellItem::GetDisplayName", result)
	}
	path := withoutVerbatimPrefix(wideAt(name))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(name)
	if !absoluteWide(path) {
		return nil, fmt.Errorf("the dropped item %s is no file of the file system", string(utf16.Decode(path)))
	}
	return longPath(path)
}

// The prefix \\?\ of a path, and the prefix \\?\UNC\ of a path of a share, which Windows passes to the file system without a change.
var (
	verbatimPrefix      = utf16.Encode([]rune(`\\?\`))
	verbatimSharePrefix = utf16.Encode([]rune(`\\?\UNC\`))
)

// withoutVerbatimPrefix returns path without the prefix \\?\, and the path of a share \\?\UNC\server\share as \\server\share.
func withoutVerbatimPrefix(path []uint16) []uint16 {
	switch {
	case hasWidePrefix(path, verbatimSharePrefix):
		return append([]uint16{'\\', '\\'}, path[len(verbatimSharePrefix):]...)
	case hasWidePrefix(path, verbatimPrefix):
		return append([]uint16(nil), path[len(verbatimPrefix):]...)
	}
	return path
}

// hasWidePrefix reports whether the UTF-16 path starts with prefix.
func hasWidePrefix(path, prefix []uint16) bool {
	return len(path) >= len(prefix) && slices.Equal(path[:len(prefix)], prefix)
}

// longPath returns the long path of the absolute path: the path with the long name of each of its folders and its file, at any length.
// GetLongPathNameW reads a path of more than 260 characters in a process that is not long-path aware only after the prefix \\?\, which it
// keeps in its answer, so the path is given with the prefix and answered without it. A path that names no file is an error.
func longPath(path []uint16) ([]uint16, error) {
	verbatim := append(append([]uint16(nil), verbatimPrefix...), path...)
	if hasWidePrefix(path, []uint16{'\\', '\\'}) {
		verbatim = append(append([]uint16(nil), verbatimSharePrefix...), path[2:]...)
	}
	verbatim = append(verbatim, 0)
	var long []uint16
	for {
		// GetLongPathNameW answers the length of the path that it copied, without its NUL, when the buffer holds the path, the length of
		// the buffer that the path needs, with its NUL, when the buffer does not, and 0 with its error when it fails.
		var buffer *uint16
		if len(long) > 0 {
			buffer = &long[0]
		}
		length, err := sys.GetLongPathName(&verbatim[0], buffer, uint32(len(long)))
		if err != nil {
			return nil, fmt.Errorf("GetLongPathNameW: %w", err)
		}
		if int(length) < len(long) {
			return withoutVerbatimPrefix(long[:length]), nil
		}
		long = make([]uint16, length)
	}
}

// absoluteWide reports whether the UTF-16 path is absolute: a drive letter with a colon and a backslash, or a share (\\server).
func absoluteWide(path []uint16) bool {
	drive := len(path) >= 3 && (path[0]|0x20 >= 'a' && path[0]|0x20 <= 'z') && path[1] == ':' && path[2] == '\\'
	share := len(path) >= 3 && path[0] == '\\' && path[1] == '\\' && path[2] != '?'
	return drive || share
}

// wideAt copies the NUL-terminated wide text at address, which is memory of COM and not of Go, without its NUL.
func wideAt(address uintptr) []uint16 {
	var text []uint16
	for at := address; ; at += 2 {
		var unit uint16
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&unit)), at, 2)
		if unit == 0 {
			return text
		}
		text = append(text, unit)
	}
}

// fileURL is the file URL of path: a directory ends with a slash, as the drop of the other systems writes it, and a path of a share
// (\\server\share) names its server as the host.
func fileURL(path string) (string, error) {
	if !filepath.IsAbs(path) {
		return "", fmt.Errorf("the dropped path %s is no absolute path", path)
	}
	info, err := os.Stat(path)
	if err != nil {
		return "", fmt.Errorf("the dropped path: %w", err)
	}
	slashed := filepath.ToSlash(path)
	address := url.URL{Scheme: "file", Path: "/" + slashed}
	if strings.HasPrefix(slashed, "//") {
		// default: a path of a share without a folder names the root of the share, whose rest is empty.
		server, rest, _ := strings.Cut(strings.TrimPrefix(slashed, "//"), "/")
		address = url.URL{Scheme: "file", Host: server, Path: "/" + rest}
	}
	if info.IsDir() && !strings.HasSuffix(address.Path, "/") {
		address.Path += "/"
	}
	return address.String(), nil
}

// dropJSON is the JSON of a drop of paths at the page point (x, y), the form of the other systems.
func dropJSON(paths []string, x, y int) (string, error) {
	urls := make([]string, 0, len(paths))
	for _, path := range paths {
		address, err := fileURL(path)
		if err != nil {
			return "", err
		}
		urls = append(urls, address)
	}
	text, err := json.Marshal(struct {
		URLs []string `json:"urls"`
		X    int      `json:"x"`
		Y    int      `json:"y"`
	}{urls, x, y})
	return string(text), err
}

// pagePoint is the point of the page under the screen point (x, y): the client point of window less the origin of the web view, in the
// pixels of the page, which are the pixels of the screen divided by the scale of window.
func pagePoint(window uintptr, bounds func() (rect, error), x, y int32) (int, int, error) {
	point := [2]int32{x, y}
	if converted, _, err := procScreenToClient.Call(window, uintptr(unsafe.Pointer(&point))); converted == 0 {
		return 0, 0, fmt.Errorf("window %#x: the screen point has no client point: %w", window, err)
	}
	frame, err := bounds()
	if err != nil {
		return 0, 0, err
	}
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(window)
	if dpi == 0 {
		return 0, 0, fmt.Errorf("window %#x: the window has no DPI", window)
	}
	scale := float64(dpi) / 96
	return int(math.Round(float64(point[0]-frame.left) / scale)), int(math.Round(float64(point[1]-frame.top) / scale)), nil
}

// dropTarget is an IDropTarget of OLE. dropTargets keeps it for as long as OLE holds it, because OLE holds an address that the
// collector does not see.
type dropTarget struct {
	vtable *[7]uintptr
	refs   int32
	window uintptr
	bounds func() (rect, error)
	drop   *fileDrop
	// effect is the effect that the drag over the window answers: a copy for a drag that offers file paths, nothing otherwise.
	effect uint32
}

var dropTargets = struct {
	sync.Mutex
	of map[uintptr]*dropTarget
}{of: map[uintptr]*dropTarget{}}

// newDropTarget returns a drop target with one reference, which the caller releases.
func newDropTarget(window uintptr, bounds func() (rect, error), drop *fileDrop) *dropTarget {
	target := &dropTarget{vtable: dropTargetVtable(), refs: 1, window: window, bounds: bounds, drop: drop}
	dropTargets.Lock()
	dropTargets.of[target.address()] = target
	dropTargets.Unlock()
	return target
}

func (t *dropTarget) address() uintptr { return uintptr(unsafe.Pointer(t)) }

// release releases the reference of the caller.
func (t *dropTarget) release() { dropTargetRelease(t.address()) }

// dropTargetOf returns the target at this, nil for an address that names no target.
func dropTargetOf(this uintptr) *dropTarget {
	dropTargets.Lock()
	defer dropTargets.Unlock()
	return dropTargets.of[this]
}

func dropTargetRelease(this uintptr) uintptr {
	dropTargets.Lock()
	defer dropTargets.Unlock()
	target := dropTargets.of[this]
	if target == nil {
		return 0
	}
	target.refs--
	if target.refs == 0 {
		delete(dropTargets.of, this)
	}
	return uintptr(target.refs)
}

// writeEffect writes effect through the pointer of OLE, which is memory of OLE and not of Go.
func writeEffect(address uintptr, effect uint32) {
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(address, uintptr(unsafe.Pointer(&effect)), unsafe.Sizeof(effect))
}

// pointOf splits a POINTL that the system passes by value in one register: x in the low half and y in the high half.
func pointOf(point uintptr) (x, y int32) {
	return int32(uint32(point)), int32(uint32(uint64(point) >> 32))
}

// deliver delivers the drop of paths at the screen point to the receiver, or writes its failure to standard error; a drop has no
// caller to answer.
func (t *dropTarget) deliver(paths []string, x, y int32) {
	fileDrops.Lock()
	receive := t.drop.receive
	fileDrops.Unlock()
	if receive == nil {
		// The file drop of the window ended, and OLE still held this target; the drop belongs to no receiver.
		fmt.Fprintf(os.Stderr, "file drop: window %#x: a drop arrived after the end of the file drop\n", t.window)
		return
	}
	pageX, pageY, err := pagePoint(t.window, t.bounds, x, y)
	if err != nil {
		fmt.Fprintf(os.Stderr, "file drop: %v\n", err)
		return
	}
	text, err := dropJSON(paths, pageX, pageY)
	if err != nil {
		fmt.Fprintf(os.Stderr, "file drop: %v\n", err)
		return
	}
	receive(text)
}

// dropTargetVtable is the vtable of the drop targets: IUnknown, then DragEnter, DragOver, DragLeave and Drop of IDropTarget.
var dropTargetVtable = sync.OnceValue(func() *[7]uintptr {
	query := syscall.NewCallback(func(this, iid, out uintptr) uintptr {
		var asked sys.GUID
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&asked)), iid, unsafe.Sizeof(asked))
		if asked != iidUnknown && asked != iidDropTarget {
			writeAddress(out, 0)
			return resultNoInterface
		}
		dropTargets.Lock()
		if target := dropTargets.of[this]; target != nil {
			target.refs++
		}
		dropTargets.Unlock()
		writeAddress(out, this)
		return 0
	})
	addRef := syscall.NewCallback(func(this uintptr) uintptr {
		dropTargets.Lock()
		defer dropTargets.Unlock()
		target := dropTargets.of[this]
		if target == nil {
			return 0
		}
		target.refs++
		return uintptr(target.refs)
	})
	release := syscall.NewCallback(dropTargetRelease)
	enter := syscall.NewCallback(func(this, data, _, _, effect uintptr) uintptr {
		if target := dropTargetOf(this); target != nil {
			target.effect = dropEffectNone
			paths, err := droppedPaths(data)
			if err != nil {
				fmt.Fprintf(os.Stderr, "file drop: %v\n", err)
			}
			if paths != nil {
				target.effect = dropEffectCopy
			}
			writeEffect(effect, target.effect)
		}
		return 0
	})
	over := syscall.NewCallback(func(this, _, _, effect uintptr) uintptr {
		if target := dropTargetOf(this); target != nil {
			writeEffect(effect, target.effect)
		}
		return 0
	})
	leave := syscall.NewCallback(func(this uintptr) uintptr {
		if target := dropTargetOf(this); target != nil {
			target.effect = dropEffectNone
		}
		return 0
	})
	drop := syscall.NewCallback(func(this, data, _, point, effect uintptr) uintptr {
		target := dropTargetOf(this)
		if target == nil {
			writeEffect(effect, dropEffectNone)
			return 0
		}
		target.effect = dropEffectNone
		paths, err := droppedPaths(data)
		if err != nil {
			fmt.Fprintf(os.Stderr, "file drop: %v\n", err)
		}
		if paths == nil {
			writeEffect(effect, dropEffectNone)
			return 0
		}
		writeEffect(effect, dropEffectCopy)
		x, y := pointOf(point)
		target.deliver(paths, x, y)
		return 0
	})
	return &[7]uintptr{query, addRef, release, enter, over, leave, drop}
})
