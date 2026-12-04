//go:build darwin && diagnostics

package darwin

import "testing"

// A directory or a still path that holds a NUL character is refused before the library is called, with the text of every
// recording module.
func TestTheRecordingRefusesANulCharacterBeforeTheLibrary(t *testing.T) {
	if err := (implementation{}).CaptureStart("/rec\x00ording", 20, 0, 10, 8); err == nil || err.Error() != "capture start failed: the directory holds a NUL character" {
		t.Errorf("the start in a directory with a NUL character answered %v", err)
	}
	if err := (implementation{}).CaptureStill(41, "/still\x00.png"); err == nil || err.Error() != "still capture failed: the path holds a NUL character" {
		t.Errorf("the still to a path with a NUL character answered %v", err)
	}
}
