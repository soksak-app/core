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

// CaptureOptions is the options argument of documentCapture (docs/spec/native-surfaces.md#region-capture). Every is the interval
// of a sequence in milliseconds, Count its number of captures and For its duration in milliseconds.
type CaptureOptions struct {
	Mode  string `json:"mode"`
	Every int64  `json:"every,omitempty"`
	Count int    `json:"count,omitempty"`
	For   int64  `json:"for,omitempty"`
}

// validateCaptureOptions refuses the options that no capture can take: a mode other than still, sequence or scroll, and a sequence
// without an interval above zero or without a bound, count or for, above zero.
func validateCaptureOptions(options CaptureOptions) error {
	switch options.Mode {
	case "still", "scroll":
		return nil
	case "sequence":
		if options.Every <= 0 {
			return errors.New("sequence capture needs every above zero")
		}
		if options.Count <= 0 && options.For <= 0 {
			return errors.New("sequence capture needs count or for above zero")
		}
		return nil
	}
	return fmt.Errorf("document capture mode %s is not implemented by the host", options.Mode)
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
	if err := validateCaptureOptions(options); err != nil {
		return "", err
	}
	// The native sequence branch is not in the series yet (F1368-3-1), so the host refuses the sequence mode rather than take a still.
	if options.Mode == "sequence" {
		return "", errors.New("document capture mode sequence is not implemented by the host")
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
	result, err := ParseDocumentCaptureResult(reply)
	switch {
	case err != nil:
		payload["error"] = err.Error()
	case result.Frames != nil:
		payload["frames"], payload["count"], payload["limited"] = result.Frames, result.Count, result.Limited
	default:
		payload["path"] = result.Path
	}
	// The reply arrives on the thread of the native callback, as the other document events do (documents.go), so it is emitted here.
	s.emitToSurface(surface, "document-capture", payload)
}

// DocumentCaptureResult is the settled result of a capture: the path of one PNG (still and scroll), or the frames of a sequence with
// their count and whether a bound ended the sequence.
type DocumentCaptureResult struct {
	Path    string
	Frames  []string
	Count   int
	Limited bool
}

// ParseDocumentCaptureResult turns the capture reply of native into a result. A reply {error} is the refusal of native, and its text
// is the error. A reply {path} with a non-empty path is a still or scroll result, and {frames, count, limited} is a sequence result;
// any other reply is an invalid reply.
func ParseDocumentCaptureResult(reply string) (DocumentCaptureResult, error) {
	invalid := fmt.Errorf("document capture answered an invalid reply: %s", reply)
	var result struct {
		Path    *string  `json:"path"`
		Error   *string  `json:"error"`
		Frames  []string `json:"frames"`
		Count   *int     `json:"count"`
		Limited *bool    `json:"limited"`
	}
	if err := json.Unmarshal([]byte(reply), &result); err != nil {
		return DocumentCaptureResult{}, invalid
	}
	if result.Error != nil {
		return DocumentCaptureResult{}, errors.New(*result.Error)
	}
	if result.Frames != nil {
		if result.Count == nil || result.Limited == nil || result.Path != nil {
			return DocumentCaptureResult{}, invalid
		}
		return DocumentCaptureResult{Frames: result.Frames, Count: *result.Count, Limited: *result.Limited}, nil
	}
	if result.Count != nil || result.Limited != nil || result.Path == nil || *result.Path == "" {
		return DocumentCaptureResult{}, invalid
	}
	return DocumentCaptureResult{Path: *result.Path}, nil
}

// newCaptureID mints the id of a capture: 16 random bytes as 32 lowercase hexadecimal characters.
func newCaptureID() (string, error) {
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		return "", fmt.Errorf("capture id: %w", err)
	}
	return hex.EncodeToString(b[:]), nil
}
