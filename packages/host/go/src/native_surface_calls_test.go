// The calls that the document of a surface sends through the native bridge are the rows of the set surface of the host call table
// (docs/spec/host-calls.json): the Go host serves exposureReply as the Rust hosts do, and serves no call that no surface runtime
// sends.
package host

import (
	"encoding/json"
	"strings"
	"testing"
)

func TestTheNativeBridgeServesTheExposureReplyOfASurfaceDocument(t *testing.T) {
	reply := []json.RawMessage{json.RawMessage(`{"id":1,"result":null}`)}
	if _, err := runNative(nil, 7, nativeCall{Method: "ExposureReply", Args: reply}); err == nil || err.Error() != "the document has no window" {
		t.Fatalf("ExposureReply without a window answers %v, want the error of a document without a window", err)
	}
	if _, err := runNative(nil, 7, nativeCall{Method: "ExposureReply", Args: []json.RawMessage{json.RawMessage(`1`)}}); err == nil || strings.HasPrefix(err.Error(), "unknown native call") {
		t.Fatalf("ExposureReply with a request that is no object answers %v, want its decoding error", err)
	}
}

func TestTheNativeBridgeServesNoCallThatNoSurfaceRuntimeSends(t *testing.T) {
	for _, method := range []string{"Motion", "CompositionDeclare", "DocumentPost"} {
		_, err := runNative(nil, 7, nativeCall{Method: method})
		if err == nil || err.Error() != "unknown native call: "+method {
			t.Errorf("%s answers %v, want unknown native call", method, err)
		}
	}
}
