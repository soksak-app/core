//go:build !darwin && !linux

package platform

import (
	"os"
	"runtime"
	"testing"
)

// The image frames of the envelope tests on an operating system without image regions: each helper fails its test with the name
// of the operating system.

// ImageFrameToken panics: this operating system presents no image, so no token of it exists.
func ImageFrameToken() map[string]any {
	panic("the image frame token is not implemented on " + runtime.GOOS)
}

// ImageFrameNonce panics: this operating system presents no image.
func ImageFrameNonce() [16]byte {
	panic("the image frame nonce is not implemented on " + runtime.GOOS)
}

// ImageFrameTransferImage fails the test: this operating system presents no image.
func ImageFrameTransferImage(t testing.TB) *os.File {
	t.Helper()
	t.Fatalf("the image frame transfer image is not implemented on %s", runtime.GOOS)
	return nil
}

// ImageFrameTokenID panics: this operating system presents no image.
func ImageFrameTokenID(*os.File) uint32 {
	panic("the image frame token identifier is not implemented on " + runtime.GOOS)
}

// ImageTokenCauses panics: this operating system presents no image.
func ImageTokenCauses() []ImageTokenCause {
	panic("the image token causes are not implemented on " + runtime.GOOS)
}
