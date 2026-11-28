package host

import (
	"encoding/json"
	"testing"
)

// contract: sidecars.view-send.grant-names-a-setting
func TestViewSidecarSendCarriesTheGrantName(t *testing.T) {
	raw := json.RawMessage(`{"source":"probe","generation":1,"sidecar":"worker","surface":"probe","body":{},"grant":"assets"}`)
	request, err := viewSidecarSendRequestFrom(raw)
	if err != nil {
		t.Fatalf("a request that names a grant was refused: %v", err)
	}
	if request.Grant == nil || *request.Grant != "assets" {
		t.Fatalf("grant = %v, want assets", request.Grant)
	}
	plain, err := viewSidecarSendRequestFrom(json.RawMessage(`{"source":"probe","generation":1,"sidecar":"worker","surface":"probe","body":{}}`))
	if err != nil || plain.Grant != nil {
		t.Fatalf("a request without a grant has grant %v, error %v", plain.Grant, err)
	}
	if _, err := viewSidecarSendRequestFrom(json.RawMessage(`{"source":"probe","generation":1,"sidecar":"worker","surface":"probe","body":{},"grant":""}`)); err == nil || err.Error() != "viewSidecarSend grant must be a non-empty name" {
		t.Fatalf("an empty grant error = %v", err)
	}
	if _, err := viewSidecarSendRequestFrom(json.RawMessage(`{"source":"probe","generation":1,"sidecar":"worker","surface":"probe","body":{},"grant":1}`)); err == nil {
		t.Fatalf("a grant that is not a name was accepted")
	}
}
