//go:build windows

package windows

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.core-root.stored-once
func TestTheCoreRootResolverIsStoredOnceAndTheImportMapIsKept(t *testing.T) {
	resolve := func(string, string) ([]byte, string, bool) { return nil, "", false }
	if err := (implementation{}).SetCoreRoot(resolve); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetCoreRoot(resolve); err == nil || err.Error() != "the core root resolver is already set" {
		t.Fatalf("second resolver: %v", err)
	}
	for _, text := range []string{`{"imports":{}}`, `{"imports":{"soksak":"soksak://core/soksak.js"}}`} {
		if err := (implementation{}).SetViewImportMap(text); err != nil {
			t.Fatal(err)
		}
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if _, _, found := coreRoot.resolve("plugin", "/a.js"); found {
		t.Fatal("the stored resolver is not the one that was set")
	}
	if coreRoot.importMap == nil || *coreRoot.importMap != `{"imports":{"soksak":"soksak://core/soksak.js"}}` {
		t.Fatalf("import map %v", coreRoot.importMap)
	}
}

// testRegion creates a document region of the surface host whose store is a folder of the test, with the states that it reports.
func testRegion(t *testing.T, host uintptr, name string) (unsafe.Pointer, *[]string) {
	t.Helper()
	states := &[]string{}
	directory := filepath.Join(os.TempDir(), fmt.Sprintf("soksak-document-%s-%d", name, os.Getpid()))
	document, err := implementation{}.CreateDocument(windowPointer(host), platform.DocumentOptions{Directory: directory, Plugin: "test",
		Label: "test"}, func(state string) { *states = append(*states, state) })
	if err != nil {
		t.Fatalf("the document region was not created: %v", err)
	}
	return document, states
}

// frameIn returns the frame of window in pixels of the client area of parent.
func frameIn(t *testing.T, window, parent uintptr) rect {
	t.Helper()
	var frame rect
	if read, _, err := procGetWindowRect.Call(window, uintptr(unsafe.Pointer(&frame))); read == 0 {
		t.Fatalf("the frame of %#x: %v", window, err)
	}
	procMapWindowPoints.Call(0, parent, uintptr(unsafe.Pointer(&frame)), 2)
	return frame
}

// contract: platform.windows.document.hidden-child-of-its-surface-host
func TestADocumentRegionIsAHiddenChildWindowOfItsSurfaceHost(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	document, _ := testRegion(t, host, "child")
	view := pointerWindow(document)
	if exists, _, _ := procIsWindow.Call(view); exists == 0 {
		t.Fatal("the region has no window")
	}
	if class := windowClassName(t, view); class != "soksak-document" {
		t.Fatalf("the region has the class %q", class)
	}
	if parent, _, _ := procGetParent.Call(view); parent != host {
		t.Fatalf("the region %#x has the parent %#x, want its surface host %#x", view, parent, host)
	}
	if visible, _, _ := procIsWindowVisible.Call(view); visible != 0 {
		t.Fatal("a new region is shown")
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.document.placed-at-its-insets
func TestAPlacedDocumentRegionLiesAtItsInsetsAndShowsAsPlaced(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	procShowWindow.Call(uintptr(window), swShowNoActivate)
	host := testSurface(t, window)
	if err := placeSurface(windowPointer(host), 0, 0, 200, 100); err != nil {
		t.Fatal(err)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	document, _ := testRegion(t, host, "placed")
	view := pointerWindow(document)
	if err := placeDocument(document, 10.25, 20, 30, 40.5, true); err != nil {
		t.Fatal(err)
	}
	dpi, _, _ := procGetDpiForWindow.Call(host)
	scale := float64(dpi) / 96
	whole := frameIn(t, host, host)
	want := rect{left: int32(math.Round(10.25 * scale)), top: int32(math.Round(20 * scale)),
		right: whole.right - whole.left - int32(math.Round(30*scale)), bottom: whole.bottom - whole.top - int32(math.Round(40.5*scale))}
	if got := frameIn(t, view, host); got != want {
		t.Fatalf("the region lies at %+v, want %+v", got, want)
	}
	if visible, _, _ := procIsWindowVisible.Call(view); visible == 0 {
		t.Fatal("a shown region is hidden")
	}
	if err := placeDocument(document, 10.25, 20, 30, 40.5, false); err != nil {
		t.Fatal(err)
	}
	if visible, _, _ := procIsWindowVisible.Call(view); visible != 0 {
		t.Fatal("a hidden region is shown")
	}
	if err := placeDocument(document, 150, 0, 150, 0, true); err != nil {
		t.Fatal(err)
	}
	if visible, _, _ := procIsWindowVisible.Call(view); visible != 0 {
		t.Fatal("a region without area is shown")
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.document.close-destroys-its-window
func TestAClosedDocumentRegionHasNoWindowAndRefusesOperations(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	closed, _ := testRegion(t, host, "closed")
	if err := closeDocument(closed); err != nil {
		t.Fatal(err)
	}
	if exists, _, _ := procIsWindow.Call(pointerWindow(closed)); exists != 0 {
		t.Fatal("the closed region has a window")
	}
	if placeDocument(closed, 0, 0, 0, 0, true) == nil {
		t.Fatal("a closed region was placed")
	}
	if _, err := loadDocument(closed, "https://example.com/"); err == nil {
		t.Fatal("a closed region loaded")
	}
	if closeDocument(closed) == nil {
		t.Fatal("a closed region was closed again")
	}
	shown, _ := testRegion(t, host, "boxes")
	var boxes []string
	(implementation{}).BoxDocument(shown, "", "[]", func(reply string) { boxes = append(boxes, reply) })
	(implementation{}).BoxDocument(shown, "a", "[]", func(reply string) { boxes = append(boxes, reply) })
	(implementation{}).BoxDocument(closed, "a", "[]", func(reply string) { boxes = append(boxes, reply) })
	if !reflect.DeepEqual(boxes, []string{`{"error":"selector must not be empty"}`, `{"error":"the document region shows no page"}`,
		`{"error":"the document region is closed"}`}) {
		t.Fatalf("the refused box queries %v", boxes)
	}
	if err := closeDocument(shown); err != nil {
		t.Fatal(err)
	}
	var replies []string
	(implementation{}).QueryDocument(closed, func(reply string) { replies = append(replies, reply) })
	if !reflect.DeepEqual(replies, []string{`{"error":"the document region is closed"}`}) {
		t.Fatalf("the query of a closed region %v", replies)
	}
	carried, _ := testRegion(t, host, "carried")
	procDestroyWindow.Call(host)
	if exists, _, _ := procIsWindow.Call(pointerWindow(carried)); exists != 0 {
		t.Fatal("the region outlived its host")
	}
	if placeDocument(carried, 0, 0, 0, 0, true) == nil {
		t.Fatal("a region of a destroyed host was placed")
	}
}

// contract: platform.windows.document.interaction-state-is-the-host-history
func TestTheInteractionStateOfARegionIsEmptyBeforeALoadAndNoneOnceClosed(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	document, _ := testRegion(t, host, "interaction")
	if state, ok := (implementation{}).DocumentInteractionState(document); !ok || state != "" {
		t.Fatalf("the interactionState of a new region is %q %v", state, ok)
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
	if state, ok := (implementation{}).DocumentInteractionState(document); ok {
		t.Fatalf("a closed region has the interactionState %q", state)
	}
}

// contract: platform.windows.document.restore-loads-the-host-history
func TestARegionRestoresOnceAndOnlyBeforeItsFirstLoad(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	saved := inTheMiddle().interactionState()
	restored, _ := testRegion(t, host, "restored")
	if err := (implementation{}).RestoreDocument(restored, saved); err != nil {
		t.Fatalf("the restore of a new region: %v", err)
	}
	const loadedRefusal = "the document region has already loaded a document"
	if err := (implementation{}).RestoreDocument(restored, saved); err == nil || err.Error() != loadedRefusal {
		t.Fatalf("a second restore: %v", err)
	}
	loaded, _ := testRegion(t, host, "loaded")
	if ok, err := loadDocument(loaded, "https://example.com/"); !ok || err != nil {
		t.Fatalf("the load: %v %v", ok, err)
	}
	if err := (implementation{}).RestoreDocument(loaded, saved); err == nil || err.Error() != loadedRefusal {
		t.Fatalf("the restore of a loaded region: %v", err)
	}
	for _, document := range []unsafe.Pointer{restored, loaded} {
		if err := closeDocument(document); err != nil {
			t.Fatal(err)
		}
	}
	if err := (implementation{}).RestoreDocument(restored, saved); err == nil || err.Error() != "the document region is closed" {
		t.Fatalf("the restore of a closed region: %v", err)
	}
}

// contract: platform.windows.document.loads-web-and-file-addresses
func TestADocumentRegionLoadsWebFileAndSoksakAddressesOnly(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	host := testSurface(t, window)
	document, _ := testRegion(t, host, "load")
	for _, address := range []string{"https://example.com/", "http://127.0.0.1:9/", "file:///C:/Windows/win.ini"} {
		if loaded, err := loadDocument(document, address); !loaded || err != nil {
			t.Fatalf("%s: loaded %v, %v", address, loaded, err)
		}
	}
	for _, address := range []string{"ftp://example.com/", "javascript:alert(1)", "not an address"} {
		if loaded, err := loadDocument(document, address); loaded || err != nil {
			t.Fatalf("%s: loaded %v, %v", address, loaded, err)
		}
	}
	if loaded, err := loadDocument(document, "soksak://test/index.html"); !loaded || err != nil {
		t.Fatalf("a soksak address was not loaded: %v, %v", loaded, err)
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

// A RECT argument follows the calling convention of the architecture: x64 passes the address of a copy, arm64 passes the 16 bytes in
// two registers (left and top, then right and bottom), and x86 passes the four fields on the stack.
func TestARectangleArgumentFollowsTheCallingConventionOfItsArchitecture(t *testing.T) {
	bounds := rect{left: 1, top: -2, right: 3, bottom: 4}
	if values, byValue := rectArguments("amd64", bounds); byValue || values != nil {
		t.Fatalf("amd64 passes a RECT by address, got values %v by value %v", values, byValue)
	}
	values, byValue := rectArguments("386", bounds)
	if !byValue || len(values) != 4 || int32(values[0]) != 1 || int32(values[1]) != -2 || int32(values[2]) != 3 || int32(values[3]) != 4 {
		t.Fatalf("386 passes the four fields, got %v by value %v", values, byValue)
	}
	if unsafe.Sizeof(uintptr(0)) < 8 {
		return
	}
	values, byValue = rectArguments("arm64", bounds)
	if !byValue || len(values) != 2 || uint64(values[0]) != 0xFFFFFFFE_00000001 || uint64(values[1]) != 0x00000004_00000003 {
		t.Fatalf("arm64 passes two registers, got %#x by value %v", values, byValue)
	}
	if _, byValue := rectArguments("riscv64", bounds); byValue {
		t.Fatal("an architecture without a WebView2 runtime passes no RECT by value")
	}
}

// A double argument follows the calling convention of the architecture: x64 takes it in the floating point register of its position,
// which the runtime loads from the integer argument, x86 takes its two halves on the stack, and arm64 takes it in d0, which the runtime
// never loads, so the call goes through a trampoline that moves the bits from x1 to d0 and branches to the method in x2.
func TestADoubleArgumentFollowsTheCallingConventionOfItsArchitecture(t *testing.T) {
	bits := math.Float64bits(1.25)
	values, trampoline := doubleArguments("386", bits)
	if trampoline || len(values) != 2 || uint32(values[0]) != uint32(bits) || uint32(values[1]) != uint32(bits>>32) {
		t.Fatalf("386 passes the two halves, got %#x trampoline %v", values, trampoline)
	}
	if code := doubleTrampoline(); len(code) != 2 || code[0] != 0x9E670020 || code[1] != 0xD61F0040 {
		t.Fatalf("the trampoline is fmov d0, x1; br x2, got %#x", code)
	}
	if unsafe.Sizeof(uintptr(0)) < 8 {
		return
	}
	values, trampoline = doubleArguments("amd64", bits)
	if trampoline || len(values) != 1 || uint64(values[0]) != bits {
		t.Fatalf("amd64 passes the bits in one argument, got %#x trampoline %v", values, trampoline)
	}
	values, trampoline = doubleArguments("arm64", bits)
	if !trampoline || len(values) != 1 || uint64(values[0]) != bits {
		t.Fatalf("arm64 passes the bits through the trampoline, got %#x trampoline %v", values, trampoline)
	}
}
