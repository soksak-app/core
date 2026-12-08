//go:build windows

package host

// Checks the section token of the image transfer of Windows (docs/spec/native-surfaces.md#image-frames-on-windows).

import (
	"encoding/json"
	"os"
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A section token takes its section from the supplier of the message, which the platform duplicates and checks: a message without
// a supplier is answered notFound, a refusal of the platform is the answer of the frame, a taken section is presented by the value
// of its handle, and a section token with an identifier, a section token without a handle and a memfd token with a handle are
// malformed (docs/spec/native-surfaces.md#image-frames-on-windows).
// contract: images.transfer.section-token-takes-the-section-of-its-supplier
func TestASectionFramePresentsTheSectionOfItsSupplier(t *testing.T) {
	savedKind, savedTake := imageTokenKind, takeImageSection
	imageTokenKind = func() (string, error) { return "section", nil }
	t.Cleanup(func() { imageTokenKind, takeImageSection = savedKind, savedTake })
	images := NewImages()
	key := ImageKey{Surface: "tab-1", Name: "view"}
	var handle int
	if err := images.Reserve(key, &ImageOwner{SidecarName: "supplier", SidecarOwner: imageStatusTestOwner{}}); err != nil {
		t.Fatal(err)
	}
	if !images.Set(key, unsafe.Pointer(&handle)) {
		t.Fatal("image was not attached")
	}
	raster, err := images.ConfigureRaster(key, 4, 2, 1, true)
	if err != nil || raster == nil {
		t.Fatalf("configure image: %+v, %v", raster, err)
	}
	envelope := func(token map[string]any, sequence int, supplier platform.ImageSupplier) MessageBody {
		body, err := json.Marshal(map[string]any{"image": map[string]any{
			"name": "view", "token": token, "width": 4, "height": 2, "scale": 1.0, "format": "bgra8",
			"generation": raster.Generation, "raster": raster.Raster, "sequence": sequence,
		}})
		if err != nil {
			t.Fatal(err)
		}
		message := ReadMessageBody(body)
		message.GiveImageSupplier(supplier)
		return message
	}
	section := map[string]any{"kind": "section", "handle": uint64(1234)}

	if reply, ok := Decide(envelope(section, 1, nil), "supplier", "tab-1", images).(*Reply); !ok || reply.Reason != "notFound" {
		t.Fatalf("a section token without a supplier was decided %+v, want notFound", reply)
	}
	takeImageSection = func(platform.ImageSupplier, uint64, int, int) (*os.File, *platform.ImageRefusal) {
		return nil, &platform.ImageRefusal{Reason: "size", Text: "the section holds 4 bytes, not 4 × 4 × 2 = 32"}
	}
	if reply, ok := Decide(envelope(section, 2, testImageSupplier{}), "supplier", "tab-1", images).(*Reply); !ok || reply.Reason != "size" {
		t.Fatalf("a section that the platform refused was decided %+v, want size", reply)
	}
	// The taken section stands as a file that the decision only passes on.
	image, err := os.Open(os.DevNull)
	if err != nil {
		t.Fatal(err)
	}
	defer image.Close()
	var taken []any
	takeImageSection = func(supplier platform.ImageSupplier, handle uint64, width, height int) (*os.File, *platform.ImageRefusal) {
		taken = []any{supplier, handle, width, height}
		return image, nil
	}
	present, ok := Decide(envelope(section, 3, testImageSupplier{}), "supplier", "tab-1", images).(*Present)
	if !ok || present.Image != image || present.ID != uint32(image.Fd()) {
		t.Fatalf("the section frame was decided %+v, want a present of the taken section", present)
	}
	if want := []any{testImageSupplier{}, uint64(1234), 4, 2}; !reflect.DeepEqual(taken, want) {
		t.Fatalf("the platform took %v, want %v", taken, want)
	}
	for _, token := range []map[string]any{
		{"kind": "section"},
		{"kind": "section", "handle": uint64(1234), "id": uint32(7)},
	} {
		if decision, ok := Decide(envelope(token, 4, testImageSupplier{}), "supplier", "tab-1", images).(*NotImage); !ok {
			t.Fatalf("the token %v was decided %+v, want a malformed envelope", token, decision)
		}
	}
	// A token of the kind of the platform that names a handle is malformed too.
	imageTokenKind = func() (string, error) { return "memfd", nil }
	memfd := map[string]any{"kind": "memfd", "handle": uint64(1234)}
	if decision, ok := Decide(envelope(memfd, 4, testImageSupplier{}), "supplier", "tab-1", images).(*NotImage); !ok {
		t.Fatalf("the token %v was decided %+v, want a malformed envelope", memfd, decision)
	}
}
