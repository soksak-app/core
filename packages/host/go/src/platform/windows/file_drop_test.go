//go:build windows

package windows

import (
	"encoding/json"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"testing"
	"unicode/utf16"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	procSHCreateDataObject = shell32.NewProc("SHCreateDataObject")
	procGlobalAlloc        = kernel32.NewProc("GlobalAlloc")
	procGlobalLock         = kernel32.NewProc("GlobalLock")
	procGlobalUnlock       = kernel32.NewProc("GlobalUnlock")
)

// The vtable slots of IDropTarget and of IDataObject that the tests call.
const (
	dropTargetDragEnter = 3
	dropTargetDragOver  = 4
	dropTargetDrop      = 6
	dataObjectSetData   = 7
	ghnd                = 0x0042
)

var iidDataObject = sys.GUID{Data1: 0x0000010e, Data2: 0x0000, Data3: 0x0000, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}

// startOLE starts OLE on the thread of the test, which testWindow locked. The thread stays locked past the unlock of testWindow, so it
// ends with the test and no later test runs on a thread whose OLE an earlier test started.
func startOLE(t *testing.T) {
	t.Helper()
	runtime.LockOSThread()
	if err := startThreadOLE(); err != nil {
		t.Fatal(err)
	}
}

// emptyData returns a data object of the shell that offers nothing, with one reference that the test releases.
func emptyData(t *testing.T) uintptr {
	t.Helper()
	var data uintptr
	if result, _, _ := procSHCreateDataObject.Call(0, 0, 0, 0, uintptr(unsafe.Pointer(&iidDataObject)), uintptr(unsafe.Pointer(&data))); failedResult(result) {
		t.Fatal(resultError("SHCreateDataObject", result))
	}
	t.Cleanup(func() { comCall(data, slotRelease) })
	return data
}

// filesData returns a data object of the shell that offers paths as CF_HDROP, as the shell offers the files that a person drags.
func filesData(t *testing.T, paths ...string) uintptr {
	t.Helper()
	wide := make([][]uint16, 0, len(paths))
	for _, path := range paths {
		wide = append(wide, utf16.Encode([]rune(path)))
	}
	return filesDataWide(t, wide...)
}

// filesDataWide returns a data object of the shell that offers the names, sequences of UTF-16 code units, as CF_HDROP.
func filesDataWide(t *testing.T, paths ...[]uint16) uintptr {
	t.Helper()
	data := emptyData(t)
	var names []uint16
	for _, path := range paths {
		names = append(names, path...)
		names = append(names, 0)
	}
	names = append(names, 0)
	// DROPFILES: pFiles, pt, fNC and fWide.
	const header = 20
	size := header + len(names)*2
	memory, _, err := procGlobalAlloc.Call(ghnd, uintptr(size))
	if memory == 0 {
		t.Fatalf("the test drop was not allocated: %v", err)
	}
	base, _, err := procGlobalLock.Call(memory)
	if base == 0 {
		t.Fatalf("the test drop was not locked: %v", err)
	}
	fields := []uint32{header, 0, 0, 0, 1}
	procRtlMoveMemory.Call(base, uintptr(unsafe.Pointer(&fields[0])), header)
	procRtlMoveMemory.Call(base+header, uintptr(unsafe.Pointer(&names[0])), uintptr(len(names)*2))
	// default: GlobalUnlock answers 0 when the lock count reaches zero, which is the end of the only lock.
	procGlobalUnlock.Call(memory)
	format := formatEtc{format: cfHdrop, aspect: dvaspectContent, index: -1, tymed: tymedHGlobal}
	medium := stgMedium{tymed: tymedHGlobal, handle: memory}
	if result := comCall(data, dataObjectSetData, uintptr(unsafe.Pointer(&format)), uintptr(unsafe.Pointer(&medium)), 1); failedResult(result) {
		t.Fatal(resultError("SetData", result))
	}
	return data
}

// dropScreenPoint is the screen point of the client point (x, y) of window as the one register in which the system passes a POINTL.
func dropScreenPoint(t *testing.T, window uintptr, x, y int32) uintptr {
	t.Helper()
	point := [2]int32{x, y}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&point))); converted == 0 {
		t.Fatalf("the test point was not converted: %v", err)
	}
	return uintptr(uint32(point[0])) | uintptr(uint64(uint32(point[1]))<<32)
}

// pagePixels is the length in the pixels of the page of length client pixels of window.
func pagePixels(window uintptr, length int) int {
	dpi, _, _ := procGetDpiForWindow.Call(window)
	return int(math.Round(float64(length) / (float64(dpi) / 96)))
}

// testTarget returns a drop target of window whose web view lies at (10, 20) of the client area, with the drops that it delivered.
func testTarget(t *testing.T, window uintptr) (*dropTarget, *[]string) {
	t.Helper()
	received := &[]string{}
	drop := &fileDrop{receive: func(text string) { *received = append(*received, text) }}
	target := newDropTarget(window, func() (rect, error) { return rect{10, 20, 310, 220}, nil }, drop)
	t.Cleanup(target.release)
	return target, received
}

// contract: platform.windows.file-drop.drop-delivers-file-urls
func TestADropOfFilesDeliversTheirURLsAtThePagePoint(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	startOLE(t)
	root := t.TempDir()
	file := filepath.Join(root, "a file.txt")
	folder := filepath.Join(root, "folder")
	if err := os.WriteFile(file, []byte("dropped"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Mkdir(folder, 0o700); err != nil {
		t.Fatal(err)
	}
	target, received := testTarget(t, window)
	data := filesData(t, file, folder)
	point := dropScreenPoint(t, window, 110, 220)
	effect := new(uint32)
	comCall(target.address(), dropTargetDragEnter, data, 0, point, uintptr(unsafe.Pointer(effect)))
	if *effect != dropEffectCopy {
		t.Fatalf("the drag answered %d, want a copy", *effect)
	}
	comCall(target.address(), dropTargetDrop, data, 0, point, uintptr(unsafe.Pointer(effect)))
	if *effect != dropEffectCopy {
		t.Fatalf("the drop answered %d, want a copy", *effect)
	}
	if len(*received) != 1 {
		t.Fatalf("received %d drops, want 1", len(*received))
	}
	var got struct {
		URLs []string `json:"urls"`
		X    int      `json:"x"`
		Y    int      `json:"y"`
	}
	if err := json.Unmarshal([]byte((*received)[0]), &got); err != nil {
		t.Fatal(err)
	}
	wantFile := "file:///" + strings.ReplaceAll(filepath.ToSlash(file), " ", "%20")
	wantFolder := "file:///" + filepath.ToSlash(folder) + "/"
	if !slices.Equal(got.URLs, []string{wantFile, wantFolder}) {
		t.Fatalf("urls %q, want %q", got.URLs, []string{wantFile, wantFolder})
	}
	if got.X != pagePixels(window, 100) || got.Y != pagePixels(window, 200) {
		t.Fatalf("point (%d, %d), want (%d, %d)", got.X, got.Y, pagePixels(window, 100), pagePixels(window, 200))
	}
}

// contract: platform.windows.file-drop.drag-without-files-is-refused
func TestADragWithoutFilesIsRefused(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	startOLE(t)
	target, received := testTarget(t, window)
	data := emptyData(t)
	point := dropScreenPoint(t, window, 5, 5)
	effect := new(uint32)
	*effect = dropEffectCopy
	comCall(target.address(), dropTargetDragEnter, data, 0, point, uintptr(unsafe.Pointer(effect)))
	if *effect != dropEffectNone {
		t.Fatalf("the drag answered %d, want none", *effect)
	}
	*effect = dropEffectCopy
	comCall(target.address(), dropTargetDragOver, 0, point, uintptr(unsafe.Pointer(effect)))
	if *effect != dropEffectNone {
		t.Fatalf("the move answered %d, want none", *effect)
	}
	comCall(target.address(), dropTargetDrop, data, 0, point, uintptr(unsafe.Pointer(effect)))
	if *effect != dropEffectNone || len(*received) != 0 {
		t.Fatalf("the drop answered %d and delivered %q, want none", *effect, *received)
	}
}

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
func TestTheFileDropTakesTheDropsOfTheWindowAndItsDescendants(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	startOLE(t)
	class, _ := sys.UTF16PtrFromString("STATIC")
	child, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, wsChild, 0, 0, 10, 10, window, 0, 0, 0)
	if child == 0 {
		t.Fatalf("the test child window was not created: %v", err)
	}
	bounds := func() (rect, error) { return rect{}, nil }
	if err := startFileDrop(window, bounds, func(string) {}); err != nil {
		t.Fatal(err)
	}
	fileDrops.Lock()
	registered := slices.Clone(fileDrops.of[window].registered)
	fileDrops.Unlock()
	if len(registered) == 0 || registered[0] != window || !slices.Contains(registered, child) {
		t.Fatalf("registered %#x, want the window %#x first and its child %#x", registered, window, child)
	}
	// A second file drop of the window replaces the first one.
	if err := startFileDrop(window, bounds, func(string) {}); err != nil {
		t.Fatal(err)
	}
	fileDrops.Lock()
	again := len(fileDrops.of[window].registered)
	fileDrops.Unlock()
	if again != len(registered) {
		t.Fatalf("the second drop registered %d windows, want %d", again, len(registered))
	}
	// The destruction of the window ends its file drop.
	destroyTestWindow(t, window)
	fileDrops.Lock()
	_, left := fileDrops.of[window]
	fileDrops.Unlock()
	if left {
		t.Fatal("the file drop outlived its window")
	}
}

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
func TestAWebViewThatIsNoMainWebViewTakesNoFileDrop(t *testing.T) {
	holdDesktop(t)
	var controller byte
	err := (implementation{}).FileDrop(unsafe.Pointer(&controller), func(string) {})
	if err == nil || !strings.Contains(err.Error(), "is no registered main web view") {
		t.Fatalf("error %v, want a refusal of a web view that is no main web view", err)
	}
}

// oleChild names the process of TestTheFileDropStartsOLEInAProcessWithOnlyCOM that registers the file drop.
const oleChild = "SOKSAK_TEST_FILE_DROP_OLE_CHILD"

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
func TestTheFileDropStartsOLEInAProcessWithOnlyCOM(t *testing.T) {
	if os.Getenv(oleChild) != "" {
		holdDesktop(t)
		fileDropWithOnlyCOM(t)
		return
	}
	// The child holds the desktop lock while it starts its file drop, so this process, which waits for the child, does not hold it.
	// OLE that a thread of the process started lets RegisterDragDrop succeed on the other threads, so the drop runs in a process of its
	// own, as in a framework that starts only the apartment that WebView2 requires.
	child := exec.Command(os.Args[0], "-test.run=^TestTheFileDropStartsOLEInAProcessWithOnlyCOM$", "-test.count=1")
	child.Env = append(os.Environ(), oleChild+"=1")
	if output, err := child.CombinedOutput(); err != nil {
		t.Fatalf("the file drop of the child failed: %v: %s", err, output)
	}
}

// fileDropWithOnlyCOM starts the file drop of a window on a thread that started COM and no OLE.
func fileDropWithOnlyCOM(t *testing.T) {
	window := testWindow(t)
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		t.Fatal(err)
	}
	if err := startFileDrop(window, func() (rect, error) { return rect{}, nil }, func(string) {}); err != nil {
		t.Fatal(err)
	}
}

var (
	procSHParseDisplayName = shell32.NewProc("SHParseDisplayName")
	procILFree             = shell32.NewProc("ILFree")
	procILClone            = shell32.NewProc("ILClone")
	procILRemoveLastID     = shell32.NewProc("ILRemoveLastID")
	procILFindLastID       = shell32.NewProc("ILFindLastID")
)

// contract: platform.windows.file-drop.drop-delivers-file-urls
func TestADropOfAPathOf260CharactersOrMoreDeliversThePath(t *testing.T) {
	holdDesktop(t)
	testWindow(t)
	startOLE(t)
	// A folder of a name of 200 characters in a folder of another 200 holds a path longer than 260 characters.
	long := filepath.Join(t.TempDir(), strings.Repeat("d", 200), strings.Repeat("e", 200))
	if err := os.MkdirAll(long, 0o700); err != nil {
		t.Fatal(err)
	}
	name, err := sys.UTF16PtrFromString(long)
	if err != nil {
		t.Fatal(err)
	}
	var item uintptr
	if result, _, _ := procSHParseDisplayName.Call(uintptr(unsafe.Pointer(name)), 0, uintptr(unsafe.Pointer(&item)), 0, 0); failedResult(result) {
		t.Fatal(resultError("SHParseDisplayName", result))
	}
	defer procILFree.Call(item)
	// The shell names the items of a data object relative to their folder, as File Explorer does; a data object of a list relative to
	// the desktop offers no shell item list (DV_E_FORMATETC).
	folder, _, _ := procILClone.Call(item)
	if folder == 0 {
		t.Fatal("ILClone answered no list")
	}
	defer procILFree.Call(folder)
	if removed, _, _ := procILRemoveLastID.Call(folder); removed == 0 {
		t.Fatal("ILRemoveLastID removed no item")
	}
	child, _, _ := procILFindLastID.Call(item)
	var data uintptr
	items := [1]uintptr{child}
	if result, _, _ := procSHCreateDataObject.Call(folder, 1, uintptr(unsafe.Pointer(&items[0])), 0, uintptr(unsafe.Pointer(&iidDataObject)), uintptr(unsafe.Pointer(&data))); failedResult(result) {
		t.Fatal(resultError("SHCreateDataObject", result))
	}
	defer comCall(data, slotRelease)
	// The shell items of the data hold the path whatever its length.
	if got, err := shellItemPaths(data); err != nil || len(got) != 1 || string(utf16.Decode(got[0])) != long {
		names := make([]string, 0, len(got))
		for _, name := range got {
			names = append(names, string(utf16.Decode(name)))
		}
		t.Fatalf("shell item paths %q, %v, want %q", names, err, long)
	}
	if got, err := droppedPaths(data); err != nil || !slices.Equal(got, []string{long}) {
		t.Fatalf("dropped paths %q, %v, want %q", got, err, long)
	}
}

// contract: platform.windows.file-drop.drop-delivers-file-urls
func TestAShortOrVerbatimNameOfADroppedPathIsReadAsItsLongPath(t *testing.T) {
	holdDesktop(t)
	long := filepath.Join(t.TempDir(), strings.Repeat("d", 200), strings.Repeat("e", 200))
	if err := os.MkdirAll(long, 0o700); err != nil {
		t.Fatal(err)
	}
	wide := utf16.Encode([]rune(long))
	verbatim := append(append([]uint16(nil), verbatimPrefix...), wide...)
	// The shell gives a process that is not long-path aware the path with the short (8.3) names of its folders where the volume keeps
	// short names, the form that GetShortPathNameW gives, which is the long path on a volume that keeps none.
	name := append(append([]uint16(nil), verbatim...), 0)
	short := make([]uint16, 32768)
	length, err := sys.GetShortPathName(&name[0], &short[0], uint32(len(short)))
	if err != nil || int(length) >= len(short) {
		t.Fatalf("GetShortPathNameW answered %d, %v", length, err)
	}
	if got, err := longPath(withoutVerbatimPrefix(short[:length])); err != nil || !slices.Equal(got, wide) {
		t.Fatalf("long path of the short path %q, %v, want %q", string(utf16.Decode(got)), err, long)
	}
	// On a volume that keeps no short names the shell gives the path after the prefix \\?\.
	if got := withoutVerbatimPrefix(verbatim); !slices.Equal(got, wide) {
		t.Fatalf("path without the prefix %q, want %q", string(utf16.Decode(got)), long)
	}
	if got, err := longPath(withoutVerbatimPrefix(verbatim)); err != nil || !slices.Equal(got, wide) {
		t.Fatalf("long path of the verbatim path %q, %v, want %q", string(utf16.Decode(got)), err, long)
	}
	// A path of a share after the prefix \\?\UNC\ is the path that starts with \\.
	if got := string(utf16.Decode(withoutVerbatimPrefix(utf16.Encode([]rune(`\\?\UNC\server\share\file`))))); got != `\\server\share\file` {
		t.Fatalf("path of a share without the prefix %q", got)
	}
	// A path that names no file is an error.
	if _, err := longPath(utf16.Encode([]rune(filepath.Join(long, "missing")))); err == nil || !strings.Contains(err.Error(), "GetLongPathNameW") {
		t.Fatalf("long path of a missing file answered %v", err)
	}
}

// contract: platform.windows.file-drop.unpaired-surrogate-is-refused
func TestAPathWithAnUnpairedSurrogateIsRefusedAndNotChanged(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	startOLE(t)
	// A name of Windows may hold a surrogate without its pair; no file is needed, because the drop reads the names that the data offers.
	name := append(utf16.Encode([]rune(`C:\dropped-`)), 0xD800)
	data := filesDataWide(t, name)
	// The names are read without loss: the code unit is the one that the data holds.
	read, err := hdropPaths(data)
	if err != nil {
		t.Fatalf("the read of the names: %v", err)
	}
	if len(read) != 1 || !slices.Equal(read[0], name) {
		t.Fatalf("names %v, want %v", read, name)
	}
	if paths, err := droppedPaths(data); err == nil || !strings.Contains(err.Error(), "without its pair") {
		t.Fatalf("paths %q, error %v, want the refusal of the path", paths, err)
	}
	target, received := testTarget(t, window)
	point := dropScreenPoint(t, window, 5, 5)
	effect := uint32(dropEffectCopy)
	comCall(target.address(), dropTargetDragEnter, data, 0, point, uintptr(unsafe.Pointer(&effect)))
	if effect != dropEffectNone {
		t.Fatalf("the drag answered %d, want none", effect)
	}
	comCall(target.address(), dropTargetDrop, data, 0, point, uintptr(unsafe.Pointer(&effect)))
	if effect != dropEffectNone || len(*received) != 0 {
		t.Fatalf("the drop answered %d and delivered %q, want none", effect, *received)
	}
}
