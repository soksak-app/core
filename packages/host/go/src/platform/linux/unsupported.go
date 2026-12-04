//go:build linux

package linux

import (
	"fmt"
	"unsafe"
)

// unsupported returns the error for the operation name, which is not implemented on Linux.
func unsupported(name string) error {
	return fmt.Errorf("%s is not implemented on linux", name)
}

func (implementation) CollectGarbage(unsafe.Pointer) error {
	return unsupported("JavaScript garbage collection")
}

func (implementation) DockItems() (string, error) {
	return "", unsupported("Dock menu")
}

// BundleOriginalPath fails: Linux has no application bundle and no contract of the application update, whose replacement of the
// bundle reads this path.
func (implementation) BundleOriginalPath(string) (string, error) {
	return "", unsupported("bundle original path")
}

func (implementation) DockSelect(string) error {
	return unsupported("Dock menu")
}

func (implementation) CaptureDocument(unsafe.Pointer, string, string, func(string)) error {
	return unsupported("document capture")
}

func (implementation) SetDocumentViewportMarker(unsafe.Pointer, bool) ([3]uint8, float64, error) {
	return [3]uint8{}, 0, unsupported("native document viewport marker")
}

func (implementation) DrawDocumentsCovered(unsafe.Pointer, bool) error {
	return unsupported("covered drawing of document regions")
}

func (implementation) SampleThreads(string) error {
	return unsupported("thread sampling")
}
