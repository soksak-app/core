//go:build darwin && diagnostics

package darwin

import "testing"

// A directory or a still path that holds a NUL character is refused before the library is called, with the text of every
// recording module.
// contract: recording.capture.refuses-a-nul-before-the-library
func TestTheRecordingRefusesANulCharacterBeforeTheLibrary(t *testing.T) {
	if err := (implementation{}).CaptureStart("/rec\x00ording", 20, 0, 10, 8); err == nil || err.Error() != "capture start failed: the directory holds a NUL character" {
		t.Errorf("the start in a directory with a NUL character answered %v", err)
	}
	if err := (implementation{}).CaptureStill(41, "/still\x00.png", 1); err == nil || err.Error() != "still capture failed: the path holds a NUL character" {
		t.Errorf("the still to a path with a NUL character answered %v", err)
	}
}

// The failure of an open, a start, a still and a hold of a new window carries the prefix of every recording module, and a
// failure without a native text states that it has no reason.
// contract: platform.darwin.recording-errors-carry-the-module-prefix
func TestTheRecordingErrorsCarryThePrefixOfEveryRecordingModule(t *testing.T) {
	for _, operation := range []string{"capture open failed", "capture start failed", "still capture failed"} {
		if err := captureAnswerError(operation, captureAnswer{failure: "the window is gone", failed: true}); err == nil || err.Error() != operation+": the window is gone" {
			t.Errorf("the failed answer of %q answered %v", operation, err)
		}
		if err := captureAnswerError(operation, captureAnswer{}); err == nil || err.Error() != operation+": native failure has no reason" {
			t.Errorf("the answer of %q without a result answered %v", operation, err)
		}
		if err := captureAnswerError(operation, captureAnswer{result: 1}); err != nil {
			t.Errorf("the successful answer of %q answered %v", operation, err)
		}
	}
	if err := captureCallError("capture hold of a new window failed", false, nil); err == nil || err.Error() != "capture hold of a new window failed: native failure has no reason" {
		t.Errorf("the failed hold of a new window answered %v", err)
	}
}
