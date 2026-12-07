//go:build linux

package linux

// The image regions of the surface hosts through the image functions of the native library (host_api_image.h). Each function
// runs its native call on the main thread through hostRunOnMain, and the library gives the events of a region to the host
// callback image_changed with the context that imageCreate took, and each frame that a region in the lease mode stops holding to
// the host callback image_released with the lease that imageCreate took (callback_handlers.go).
//
// The token of a frame on Linux is the descriptor of a sealed memfd, which the token id of a presentation holds and the caller
// keeps; a memfd token has no nonce. A region in the lease mode holds the file of its presented frame itself
// (docs/spec/native-surfaces.md#image-frames-on-linux).

import (
	"errors"
	"net"
	"os"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	imageCreate               func(surface unsafe.Pointer, name string, context, lease uintptr) unsafe.Pointer
	mainSpRegionPlace         func(region unsafe.Pointer, left, top, right, bottom float64, visible bool)
	mainSpRegionRaster        func(region unsafe.Pointer, out *float64) bool
	mainSpRegionSurfacePlaced func(region unsafe.Pointer) bool
	mainSpRegionBackground    func(region unsafe.Pointer, enabled bool)
	mainSpRegionWantFrame     func(region unsafe.Pointer)
	mainSpRegionFacts         func(region unsafe.Pointer) *byte
	mainSpRegionPresent       func(region unsafe.Pointer, tokenID uint32, nonce *byte, width, height, scale float64, generation, raster uint64, sequence int32) bool
	mainSpRegionLastError     func(region unsafe.Pointer) *byte
	mainSpRegionFocus         func(region unsafe.Pointer)
	mainSpRegionCaret         func(region unsafe.Pointer, x, y, w, h float64)
	mainSpRegionText          func(region unsafe.Pointer, utf8 string)
	mainSpRegionClose         func(region unsafe.Pointer)
)

func init() {
	bind("imageCreate", &imageCreate)
	bind("main_sp_region_place", &mainSpRegionPlace)
	bind("main_sp_region_raster", &mainSpRegionRaster)
	bind("main_sp_region_surface_placed", &mainSpRegionSurfacePlaced)
	bind("main_sp_region_background", &mainSpRegionBackground)
	bind("main_sp_region_want_frame", &mainSpRegionWantFrame)
	bind("main_sp_region_facts", &mainSpRegionFacts)
	bind("main_sp_region_present", &mainSpRegionPresent)
	bind("main_sp_region_last_error", &mainSpRegionLastError)
	bind("main_sp_region_focus", &mainSpRegionFocus)
	bind("main_sp_region_caret", &mainSpRegionCaret)
	bind("main_sp_region_text", &mainSpRegionText)
	bind("main_sp_region_close", &mainSpRegionClose)
}

// ImageTokenKind is the token kind of the images of Linux: a sealed memfd whose descriptor comes with the line of the envelope.
func (implementation) ImageTokenKind() string { return "memfd" }

// ChildImageSupplier is nil: the transfer image of Linux comes with the line of its envelope, so no process supplies a handle.
func (implementation) ChildImageSupplier(int) (platform.ImageSupplier, error) { return nil, nil }

// ServiceImageSupplier is nil: the transfer image of Linux comes with the line of its envelope, so no process supplies a handle.
func (implementation) ServiceImageSupplier(net.Conn) (platform.ImageSupplier, error) { return nil, nil }

// TakeImageSection refuses the frame: a section token is an image of Windows, and the token kind of Linux is memfd.
func (implementation) TakeImageSection(platform.ImageSupplier, uint64, int, int) (*os.File, *platform.ImageRefusal) {
	return nil, &platform.ImageRefusal{Reason: "unsupported", Text: "a section token is an image of windows"}
}

// images are the event receiver handles of each open region, and leases the receivers of the released frames of each region in
// the lease mode. They are read and changed only in main-thread steps.
var images = map[unsafe.Pointer]handles.Handle{}
var leases = map[unsafe.Pointer]handles.Handle{}

// imageChanged is the callback image_changed: it gives the event of a region to its receiver.
func imageChanged(context uintptr, json *byte) {
	changed := handles.Handle(context).Value().(func(string))
	changed(goString(json))
}

// imageReleased is the callback image_released: it gives a frame that a region in the lease mode stops holding to the receiver of
// its lease.
func imageReleased(context uintptr, generation, raster uint64, sequence int32) {
	released := handles.Handle(context).Value().(func(uint64, uint64, int))
	released(generation, raster, int(sequence))
}

// CreateImage creates a hidden region named name in the surface host surface; a receiver of released frames puts it in the lease
// mode.
func (implementation) CreateImage(surface unsafe.Pointer, name string, changed func(event string),
	released func(generation, raster uint64, sequence int)) (unsafe.Pointer, error) {
	if err := withoutNul("image region: the name", name); err != nil {
		return nil, err
	}
	receiver := handles.NewHandle(changed)
	var lease handles.Handle
	if released != nil {
		lease = handles.NewHandle(released)
	}
	image := imageCreate(surface, name, uintptr(receiver), uintptr(lease))
	if image == nil {
		receiver.Delete()
		if lease != 0 {
			lease.Delete()
		}
		return nil, errors.New("cannot create an image region in this surface")
	}
	images[image] = receiver
	if lease != 0 {
		leases[image] = lease
	}
	return image, nil
}

func (implementation) PlaceImage(image unsafe.Pointer, left, top, right, bottom float64, visible bool) {
	mainSpRegionPlace(image, left, top, right, bottom, visible)
}

func (implementation) RasterImage(image unsafe.Pointer) (int, int, float64, bool) {
	var out [3]float64
	ok := mainSpRegionRaster(image, &out[0])
	return int(out[0]), int(out[1]), out[2], ok
}

func (implementation) SurfacePlacedImage(image unsafe.Pointer) bool {
	return mainSpRegionSurfacePlaced(image)
}

// PresentImage presents the sealed memfd tokenID: a copy, or in the lease mode the held file. A memfd token has no nonce, so none
// is passed. The error is the reason of a refusal.
func (implementation) PresentImage(image unsafe.Pointer, tokenID uint32, _ [16]byte, width, height, scale float64,
	generation, raster uint64, sequence int) error {
	if mainSpRegionPresent(image, tokenID, nil, width, height, scale, generation, raster, int32(sequence)) {
		return nil
	}
	reason := mainSpRegionLastError(image)
	if reason == nil {
		return errors.New("image presentation rejected without a native reason")
	}
	return errors.New(ownedText(reason))
}

func (implementation) FocusImage(image unsafe.Pointer) {
	mainSpRegionFocus(image)
}

func (implementation) CaretImage(image unsafe.Pointer, x, y, w, h float64) {
	mainSpRegionCaret(image, x, y, w, h)
}

// TextImage gives the text of the region to its input method. The caller rejects a text that holds a NUL character.
func (implementation) TextImage(image unsafe.Pointer, utf8 string) {
	mainSpRegionText(image, utf8)
}

func (implementation) SetImageBackground(image unsafe.Pointer, enabled bool) {
	mainSpRegionBackground(image, enabled)
}

func (implementation) FactsImage(image unsafe.Pointer) (string, error) {
	json := mainSpRegionFacts(image)
	if json == nil {
		return "", errors.New("image facts are unavailable")
	}
	return ownedText(json), nil
}

// CloseImage removes the region; its receivers are deleted after the library calls no more event of it. Closing releases the held
// frame of a region in the lease mode through its receiver before it returns.
func (implementation) CloseImage(image unsafe.Pointer) {
	mainSpRegionClose(image)
	if receiver, ok := images[image]; ok {
		receiver.Delete()
		delete(images, image)
	}
	if lease, ok := leases[image]; ok {
		lease.Delete()
		delete(leases, image)
	}
}

func (implementation) WantImageFrame(image unsafe.Pointer) error {
	mainSpRegionWantFrame(image)
	return nil
}
