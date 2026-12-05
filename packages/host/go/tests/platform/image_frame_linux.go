package platform

import (
	"os"
	"testing"

	"golang.org/x/sys/unix"
)

// The image frames of the envelope tests on Linux: a memfd token, which names its image through the transfer image that comes
// with its line (docs/spec/native-surfaces.md#image-frames-on-linux).

// ImageFrameToken is the token of a frame of the platform: a memfd token, which names neither an identifier nor a nonce.
func ImageFrameToken() map[string]any { return map[string]any{"kind": "memfd"} }

// ImageFrameNonce is the nonce that the decision presents for a frame of the token: a memfd token has none, so it is zero.
func ImageFrameNonce() [16]byte { return [16]byte{} }

// ImageFrameTransferImage is a transfer image as a supplier sends it: a memfd sealed against shrinking and growing. The test
// closes it when the decision does not take it.
func ImageFrameTransferImage(t testing.TB) *os.File {
	t.Helper()
	descriptor, err := unix.MemfdCreate("soksak-image-envelope-test", unix.MFD_ALLOW_SEALING|unix.MFD_CLOEXEC)
	if err != nil {
		t.Fatalf("memfd_create: %v", err)
	}
	if _, err := unix.FcntlInt(uintptr(descriptor), unix.F_ADD_SEALS, unix.F_SEAL_SHRINK|unix.F_SEAL_GROW); err != nil {
		unix.Close(descriptor)
		t.Fatalf("F_ADD_SEALS: %v", err)
	}
	return os.NewFile(uintptr(descriptor), "soksak-image-envelope-test")
}

// ImageFrameTokenID is the token identifier that the decision presents for a frame of image: the number of its descriptor.
func ImageFrameTokenID(image *os.File) uint32 { return uint32(image.Fd()) }

// ImageTokenCauses are the tokens of the platform kind that the host refuses with a recorded cause: a memfd token that names a
// nonce is malformed, and the record states the envelope.
func ImageTokenCauses() []ImageTokenCause {
	return []ImageTokenCause{{
		Token: map[string]any{"kind": "memfd", "nonce": "AAAA"},
		Line: func(string, int) string {
			return "surface=tab-1 sender=sidecar-a malformed image envelope: "
		},
	}}
}
