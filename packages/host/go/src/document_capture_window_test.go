package host

import (
	"context"
	"strings"
	"testing"
)

// TestTheDocumentCaptureWithoutAWindowReturnsAnError calls the document capture of a host with a context that names no window. The
// surface lookup refuses it with the error of the host call, before any capture starts, and the call does not panic.
func TestTheDocumentCaptureWithoutAWindowReturnsAnError(t *testing.T) {
	var host Host
	_, err := host.DocumentCapture(context.Background(), []byte(`{"surface":"surface","document":"document","options":{"mode":"still"}}`))
	if err == nil || !strings.Contains(err.Error(), "host call has no window") {
		t.Fatalf("DocumentCapture without a window returned %v, want the host call has no window error", err)
	}
}
