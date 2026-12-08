package platform

import (
	"fmt"
	"os"
	"testing"

	hostplatform "github.com/soksak-app/core/packages/host/go/src/platform"
)

// The image frames of the envelope tests on macOS: an IOSurface token, which names the global identifier of its surface and its
// nonce, and comes with no transfer image (docs/spec/sidecars.md#image-envelope).

// imageFrameTokenID is the global identifier that the token of the tests names.
const imageFrameTokenID = 12345

// ImageFrameToken is the token of a frame of the platform: an IOSurface token with an identifier and the nonce of the bytes 0 to
// 15, which differ from zero, so a copy of the nonce can be told apart from a nonce that was not read.
func ImageFrameToken() map[string]any {
	return map[string]any{"kind": "iosurface-global", "id": uint32(imageFrameTokenID), "nonce": "AAECAwQFBgcICQoLDA0ODw=="}
}

// ImageFrameNonce is the nonce that the decision presents for a frame of the token: the bytes 0 to 15.
func ImageFrameNonce() [16]byte {
	return [16]byte{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15}
}

// SupplyImageFrame gives the body of an envelope as it is: an IOSurface token names its surface, so neither a transfer image nor a
// supplier process comes with its line.
func SupplyImageFrame(_ testing.TB, body []byte) ([]byte, *os.File, hostplatform.ImageSupplier) {
	return body, nil, nil
}

// CheckPresentedImage checks the image that the decision presents for a frame: the global identifier of the token, without a
// transfer image.
func CheckPresentedImage(t testing.TB, _ *os.File, id uint32, presented *os.File) {
	t.Helper()
	if id != imageFrameTokenID || presented != nil {
		t.Fatalf("expected id %d without a transfer image, got %d with %v", imageFrameTokenID, id, presented)
	}
}

// ImageTokenCauses are the tokens of the platform kind that the host refuses with a recorded cause: a nonce that is not base64
// and a nonce that does not decode to 16 bytes.
func ImageTokenCauses() []ImageTokenCause {
	cause := func(nonce, want string) ImageTokenCause {
		return ImageTokenCause{
			Token: map[string]any{"kind": "iosurface-global", "id": uint32(imageFrameTokenID), "nonce": nonce},
			Line: func(frame string, sequence int) string {
				return fmt.Sprintf("surface=tab-1 name=view sender=sidecar-a %s sequence=%d %s", frame, sequence, want)
			},
		}
	}
	return []ImageTokenCause{cause("!!!", "nonce is not base64: "), cause("AAAA", "nonce is 3 bytes, want 16")}
}
