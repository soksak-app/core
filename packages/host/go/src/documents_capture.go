package host

// Region capture: the still PNG of a document region, written under the logs folder of the workspace
// (docs/spec/native-surfaces.md#region-capture). The host call replies at once with the id of the capture, and the result
// arrives as the document-capture event that only the calling surface receives.

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"path/filepath"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// CaptureOptions is the options argument of documentCapture. Native serves the still and scroll modes, so any other mode is refused.
type CaptureOptions struct {
	Mode string `json:"mode"`
}

// DocumentCaptureRequest is the argument of documentCapture: the document of the calling surface and the capture options.
type DocumentCaptureRequest struct {
	DocumentRequest
	Options CaptureOptions `json:"options"`
}

// DocumentCaptureReply is the reply of documentCapture: the 32-character lowercase hexadecimal id of the capture.
type DocumentCaptureReply struct {
	ID string `json:"id"`
}

// captureDocument starts a still or scroll capture of a document region and returns its id before native replies. The reply of native
// is delivered later as the document-capture event of the surface.
func (s *Surfaces) captureDocument(viewID uint64, req DocumentRequest, options CaptureOptions) (string, error) {
	if options.Mode != "still" && options.Mode != "scroll" {
		return "", fmt.Errorf("document capture mode %s is not implemented by the host", options.Mode)
	}
	id, err := newCaptureID()
	if err != nil {
		return "", err
	}
	surface, document := req.Surface, req.Document
	err = s.withDocument(viewID, req, func(handle unsafe.Pointer) error {
		system, err := platform.Current()
		if err != nil {
			return err
		}
		// Each capture writes into a private directory of its own id, as the diagnostic still capture does.
		directory := filepath.Join(s.host.workspace.directory, "logs", "captures", "region-"+id)
		if err := system.PrivateDirectory(directory); err != nil {
			return err
		}
		optionsJSON, err := json.Marshal(options)
		if err != nil {
			return err
		}
		system.CaptureDocument(handle, string(optionsJSON), filepath.Join(directory, "document.png"), func(value string) {
			s.documentCaptured(surface, document, id, value)
		})
		return nil
	})
	if err != nil {
		return "", err
	}
	return id, nil
}

// documentCaptured sends the document-capture event of a finished capture to the surface that made it. A reply that is not
// a path or an error is reported as the error of the event, with its text.
func (s *Surfaces) documentCaptured(surface, document, id, reply string) {
	payload := map[string]any{"surface": surface, "document": document, "id": id}
	if path, err := ParseDocumentCapture(reply); err != nil {
		payload["error"] = err.Error()
	} else {
		payload["path"] = path
	}
	// The reply arrives on the thread of the native callback, as the other document events do (documents.go), so it is emitted here.
	s.emitToSurface(surface, "document-capture", payload)
}

// ParseDocumentCapture turns the capture reply of native into the path of the PNG. A reply {error} is the refusal of native, and
// its text is the error; any other reply than {path} with a non-empty path is an invalid reply.
func ParseDocumentCapture(reply string) (string, error) {
	var result struct {
		Path  *string `json:"path"`
		Error *string `json:"error"`
	}
	if err := json.Unmarshal([]byte(reply), &result); err != nil {
		return "", fmt.Errorf("document capture answered an invalid reply: %s", reply)
	}
	if result.Error != nil {
		return "", errors.New(*result.Error)
	}
	if result.Path == nil || *result.Path == "" {
		return "", fmt.Errorf("document capture answered an invalid reply: %s", reply)
	}
	return *result.Path, nil
}

// newCaptureID mints the id of a capture: 16 random bytes as 32 lowercase hexadecimal characters.
func newCaptureID() (string, error) {
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		return "", fmt.Errorf("capture id: %w", err)
	}
	return hex.EncodeToString(b[:]), nil
}
