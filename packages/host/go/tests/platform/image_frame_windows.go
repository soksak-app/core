package platform

import (
	"encoding/json"
	"fmt"
	"os"
	"sync"
	"testing"

	"golang.org/x/sys/windows"

	hostplatform "github.com/soksak-app/core/packages/host/go/src/platform"
)

// The image frames of the envelope tests on Windows: a section token, which names the handle of a section of the paging file in
// the process of the supplier, and the supplier is this process (docs/spec/native-surfaces.md#image-frames-on-windows).

// ImageFrameToken is the token of a frame of the platform: a section token, whose handle SupplyImageFrame gives when it makes the
// section of the frame.
func ImageFrameToken() map[string]any { return map[string]any{"kind": "section"} }

// ImageFrameNonce is the nonce that the decision presents for a frame of the token: a section token has none, so it is zero.
func ImageFrameNonce() [16]byte { return [16]byte{} }

// SupplyImageFrame makes the section of an envelope whose token is a section token without a handle, of the width × 4 × height
// bytes of the envelope, names its handle in the token, and gives this process as the supplier of the message, as the readers of
// both transports give the process of the sidecar. The section is closed when the test ends. A body without such a token is
// given as it is, with this process as its supplier.
func SupplyImageFrame(t testing.TB, body []byte) ([]byte, *os.File, hostplatform.ImageSupplier) {
	t.Helper()
	supplier := imageSupplier(t)
	var envelope map[string]any
	if json.Unmarshal(body, &envelope) != nil {
		return body, nil, supplier
	}
	image, _ := envelope["image"].(map[string]any)
	token, _ := image["token"].(map[string]any)
	if token == nil || token["kind"] != "section" || token["handle"] != nil {
		return body, nil, supplier
	}
	width, _ := image["width"].(float64)
	height, _ := image["height"].(float64)
	section := newSection(t, uint64(width)*4*uint64(height))
	t.Cleanup(func() { windows.CloseHandle(section) })
	token["handle"] = uint64(section)
	supplied, err := json.Marshal(envelope)
	if err != nil {
		t.Fatal(err)
	}
	return supplied, nil, supplier
}

// imageSupplier opens this process as the supplier of the image frames of a test; it is closed when the test ends.
func imageSupplier(t testing.TB) hostplatform.ImageSupplier {
	t.Helper()
	system, err := hostplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	supplier, err := system.ChildImageSupplier(os.Getpid())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { supplier.Close() })
	return supplier
}

// newSection makes a section of the paging file of size bytes.
func newSection(t testing.TB, size uint64) windows.Handle {
	t.Helper()
	section, err := windows.CreateFileMapping(windows.InvalidHandle, nil, windows.PAGE_READWRITE, uint32(size>>32), uint32(size), nil)
	if err != nil {
		t.Fatalf("CreateFileMapping of %d bytes: %v", size, err)
	}
	return section
}

// CheckPresentedImage checks the image that the decision presents for a frame: the section that the host duplicated from the
// supplier, presented by the value of its handle, which the test closes when it ends.
func CheckPresentedImage(t testing.TB, _ *os.File, id uint32, presented *os.File) {
	t.Helper()
	if presented == nil {
		t.Fatalf("the decision presents the identifier %d without the duplicated section", id)
	}
	t.Cleanup(func() { presented.Close() })
	if want := uint32(presented.Fd()); id != want {
		t.Fatalf("the decision presents the identifier %d for the section of the handle %d", id, want)
	}
}

// pageSection is a section of one page, which is no section of a frame of 800 × 600; the test process keeps it.
var pageSection = sync.OnceValue(func() windows.Handle {
	section, err := windows.CreateFileMapping(windows.InvalidHandle, nil, windows.PAGE_READWRITE, 0, uint32(os.Getpagesize()), nil)
	if err != nil {
		panic(fmt.Sprintf("CreateFileMapping of one page: %v", err))
	}
	return section
})

// ImageTokenCauses are the tokens of the platform kind that the host refuses with a recorded cause, for a frame of 800 × 600: a
// handle that names this process and not a section, and a section of one page.
func ImageTokenCauses() []ImageTokenCause {
	cause := func(handle uint64, want string) ImageTokenCause {
		return ImageTokenCause{
			Token: map[string]any{"kind": "section", "handle": handle},
			Line: func(frame string, sequence int) string {
				return fmt.Sprintf("surface=tab-1 name=view sender=sidecar-a %s sequence=%d %s", frame, sequence, want)
			},
		}
	}
	process := uint64(windows.CurrentProcess())
	return []ImageTokenCause{
		cause(process, fmt.Sprintf("handle %d names no section: NTSTATUS ", process)),
		cause(uint64(pageSection()), fmt.Sprintf("the section holds %d bytes, not 800 × 4 × 600 = ", os.Getpagesize())),
	}
}
