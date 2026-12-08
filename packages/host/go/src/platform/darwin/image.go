//go:build darwin

package darwin

// The surface image region. The implementation is image_region.m of packages/native.

import (
	"errors"
	"net"
	"os"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// images are the event receiver handles of each image region handle, and leases the receivers of the released surfaces of
// each region in the lease mode. They are read and changed only in main-thread steps.
var images = map[unsafe.Pointer]handles.Handle{}
var leases = map[unsafe.Pointer]handles.Handle{}

// ImageTokenKind is the token kind of the images of macOS: the global identifier of an IOSurface with its nonce.
func (implementation) ImageTokenKind() string { return "iosurface-global" }

// ChildImageSupplier is nil: an IOSurface token names its image by a global identifier, so no process supplies a handle.
func (implementation) ChildImageSupplier(int) (platform.ImageSupplier, error) { return nil, nil }

// ServiceImageSupplier is nil: an IOSurface token names its image by a global identifier, so no process supplies a handle.
func (implementation) ServiceImageSupplier(net.Conn) (platform.ImageSupplier, error) { return nil, nil }

// TakeImageSection refuses the frame: a section token is an image of Windows, and the token kind of macOS is iosurface-global.
func (implementation) TakeImageSection(platform.ImageSupplier, uint64, int, int) (*os.File, *platform.ImageRefusal) {
	return nil, &platform.ImageRefusal{Reason: "unsupported", Text: "a section token is an image of windows"}
}

func goHost_image_released(context uintptr, generation, raster uint64, sequence int32) {
	released := handles.Handle(uintptr(context)).Value().(func(uint64, uint64, int))
	released(uint64(generation), uint64(raster), int(sequence))
}

func goHost_image_changed(context uintptr, json *byte) {
	changed := handles.Handle(uintptr(context)).Value().(func(string))
	changed(native.GoString(json))
}

func (implementation) CreateImage(surface unsafe.Pointer, name string, changed func(event string),
	released func(generation, raster uint64, sequence int)) (unsafe.Pointer, error) {
	if err := withoutNul("image region name", name); err != nil {
		return nil, err
	}
	cname := native.CString(name)
	defer native.Free(unsafe.Pointer(cname))
	receiver := handles.NewHandle(changed)
	var lease handles.Handle
	if released != nil {
		lease = handles.NewHandle(released)
	}
	image := native.ImageCreate(surface, cname, uintptr(receiver), uintptr(lease))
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
	native.MainSpRegionPlace(image, float64(left), float64(top), float64(right), float64(bottom), bool(visible))
}

func (implementation) RasterImage(image unsafe.Pointer) (int, int, float64, bool) {
	var out [3]float64
	ok := bool(native.MainSpRegionRaster(image, &out[0]))
	return int(out[0]), int(out[1]), float64(out[2]), ok
}

func (implementation) SurfacePlacedImage(image unsafe.Pointer) bool {
	return bool(native.MainSpRegionSurfacePlaced(image))
}

func (implementation) PresentImage(image unsafe.Pointer, tokenID uint32, nonce [16]byte, width, height, scale float64,
	generation, raster uint64, sequence int) error {
	if native.MainSpRegionPresent(image, uint32(tokenID), (*byte)(unsafe.Pointer(&nonce[0])), float64(width), float64(height), float64(scale),
		uint64(generation), uint64(raster), int32(sequence)) {
		return nil
	}
	reason := native.MainSpRegionLastError(image)
	if reason == nil {
		return errors.New("image presentation rejected without a native reason")
	}
	defer native.Free(unsafe.Pointer(reason))
	return errors.New(native.GoString(reason))
}

func (implementation) FocusImage(image unsafe.Pointer) {
	native.MainSpRegionFocus(image)
}

func (implementation) CaretImage(image unsafe.Pointer, x, y, w, h float64) {
	native.MainSpRegionCaret(image, float64(x), float64(y), float64(w), float64(h))
}

func (implementation) TextImage(image unsafe.Pointer, utf8 string) {
	ctext := native.CString(utf8)
	defer native.Free(unsafe.Pointer(ctext))
	native.MainSpRegionText(image, ctext)
}

func (implementation) CloseImage(image unsafe.Pointer) {
	// Closing releases the presented surface of a region in the lease mode through its receiver before it returns.
	native.MainSpRegionClose(image)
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
	native.MainSpRegionWantFrame(image)
	return nil
}

func (implementation) SetImageBackground(image unsafe.Pointer, enabled bool) {
	native.MainSpRegionBackground(image, bool(enabled))
}

func (implementation) FactsImage(image unsafe.Pointer) (string, error) {
	json := native.MainSpRegionFacts(image)
	if json == nil {
		return "", errors.New("image facts are unavailable")
	}
	defer native.Free(unsafe.Pointer(json))
	return native.GoString(json), nil
}
