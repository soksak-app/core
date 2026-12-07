//go:build darwin

package darwin

// The shape operations of the Go module against the native library. The library creates and changes the shape view on the main
// thread, which a test of this package does not run, so the test replaces the bound functions with ones that record their calls and
// answer as the library answers.

import (
	"fmt"
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// Each shape operation passes its window or shape and its values to the native function of its name in the order of the native
// call, and a window without a content view, for which the library creates no view, answers an error and no shape.
// contract: platform.darwin.shape-operations-reach-the-shape-view
func TestTheShapeOperationsReachTheNativeShapeView(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var calls []string
	view := new(byte)
	shape := unsafe.Pointer(view)
	native.ShapeCreate = func(window uintptr, x, y, w, h float64) unsafe.Pointer {
		calls = append(calls, fmt.Sprint("create ", window, x, y, w, h))
		if window == 0 {
			return nil
		}
		return shape
	}
	native.ShapeSetFrame = func(given unsafe.Pointer, x, y, w, h float64) {
		calls = append(calls, fmt.Sprint("frame ", given == shape, x, y, w, h))
	}
	native.ShapeSetStyle = func(given unsafe.Pointer, radius, lineWidth, fr, fg, fb, fa, lr, lg, lb, la float64) {
		calls = append(calls, fmt.Sprint("style ", given == shape, radius, lineWidth, fr, fg, fb, fa, lr, lg, lb, la))
	}
	native.SurfaceRaise = func(given unsafe.Pointer) { calls = append(calls, fmt.Sprint("raise ", given == shape)) }
	native.ShapeDestroy = func(given unsafe.Pointer) { calls = append(calls, fmt.Sprint("destroy ", given == shape)) }

	host := implementation{}
	created, err := host.CreateShape(platform.Window(7), 1, 2, 3, 4)
	if err != nil || created != shape {
		t.Fatalf("a shape of a window answered %v and %v, want the view of the library", created, err)
	}
	host.SetShapeFrame(created, 5, 6, 7, 8)
	host.RaiseShape(created)
	host.SetShapeStyle(created, 4, 1.5, [4]float64{1, 0, 0, 0.5}, [4]float64{0, 0, 1, 1})
	host.DestroyShape(created)
	missing, err := host.CreateShape(platform.Window(0), 1, 2, 3, 4)
	if err == nil || err.Error() != "the window has no content view for a shape" || missing != nil {
		t.Errorf("a window without a content view answered %v and %v", missing, err)
	}
	want := []string{
		"create 7 1 2 3 4",
		"frame true 5 6 7 8",
		"raise true",
		"style true 4 1.5 1 0 0 0.5 0 0 1 1",
		"destroy true",
		"create 0 1 2 3 4",
	}
	if !reflect.DeepEqual(calls, want) {
		t.Errorf("the library received %q, want %q", calls, want)
	}
}
