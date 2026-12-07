//go:build linux

package linux

import (
	"fmt"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A watch gives the library the window and a handle of its input, the callbacks reach that input, and the end of the watch
// reaches the library once; a window that the library refuses returns an error.
// contract: platform.linux.surface-input-watch-takes-the-press-and-the-drag
func TestASurfaceInputWatchReceivesThePressAndTheDragOfItsHandle(t *testing.T) {
	savedWatch, savedEnd := surfaceWatchMouse, surfaceUnwatchMouse
	t.Cleanup(func() { surfaceWatchMouse, surfaceUnwatchMouse = savedWatch, savedEnd })
	var owner uintptr
	surfaceWatchMouse = func(window, handle uintptr) uintptr {
		if window != 41 {
			return 0
		}
		owner = handle
		return 97
	}
	var ended []uintptr
	surfaceUnwatchMouse = func(monitor uintptr) { ended = append(ended, monitor) }
	var heard []string
	input := platform.Input{
		Press: func(view uintptr) bool { heard = append(heard, fmt.Sprintf("press %d", view)); return true },
		Point: func(phase int, x, y float64) { heard = append(heard, fmt.Sprintf("point %d %v %v", phase, x, y)) },
	}
	monitor, err := (implementation{}).WatchInput(41, input)
	if err != nil || monitor != 97 || owner == 0 {
		t.Fatalf("the watch answered %d, %v with the owner %d, want the monitor 97 and an owner", monitor, err, owner)
	}
	host := new(byte)
	arrival(t, "surface_pressed").(func(uintptr, unsafe.Pointer))(owner, unsafe.Pointer(host))
	point := arrival(t, "surface_point").(func(uintptr, int32, float64, float64))
	point(owner, 0, 130, 90)
	point(owner, 2, 140.5, 95)
	want := []string{fmt.Sprintf("press %d", uintptr(unsafe.Pointer(host))), "point 0 130 90", "point 2 140.5 95"}
	if fmt.Sprint(heard) != fmt.Sprint(want) {
		t.Fatalf("the input heard %q, want %q", heard, want)
	}
	(implementation{}).UnwatchInput(monitor)
	(implementation{}).UnwatchInput(monitor)
	if len(ended) != 1 || ended[0] != 97 {
		t.Fatalf("the end reached the library with %v, want [97]", ended)
	}
	if _, err := (implementation{}).WatchInput(43, input); err == nil {
		t.Fatal("a window that the library refused took a watch")
	}
}
