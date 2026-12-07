//go:build windows && diagnostics

package windows

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"sync/atomic"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// testTokens gives each capture call of a test a new, larger token, as the host does.
var testTokens atomic.Uint64

// stillRows reads stills.jsonl of a recording folder.
func stillRows(t *testing.T, folder string) []map[string]any {
	t.Helper()
	file, err := os.Open(filepath.Join(folder, "stills.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var rows []map[string]any
	lines := bufio.NewScanner(file)
	for lines.Scan() {
		var row map[string]any
		if err := json.Unmarshal(lines.Bytes(), &row); err != nil {
			t.Fatal(err)
		}
		rows = append(rows, row)
	}
	return rows
}

// A recording of a window writes one frame per planned still, which the reader of recordings reads, with increasing request times,
// each holding the pixels of the window, and stills.jsonl names each frame; no still is missed or late.
// contract: platform.windows.capture.recording-writes-its-frames
func TestARecordingWritesAFrameOfTheWindowForEachPlannedStill(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	capture := implementation{}
	folder := t.TempDir()
	if err := capture.CaptureOpen(int(shown.window), false); err != nil {
		t.Fatal(err)
	}
	begun := capture.CaptureClock()
	var err error
	inTestTime(testTokens.Add(1), func(token uint64) { err = capture.CaptureStart(folder, 20, 0, 5, token) })
	if err != nil {
		t.Fatal(err)
	}
	// The stop waits for a still requested at or after the plan of still 4, 80 ms after the start.
	var written int
	inTestTime(testTokens.Add(1), func(token uint64) { written, err = capture.CaptureStop(begun+80, token) })
	if err != nil || written != 5 {
		t.Fatalf("the stop wrote %d frames, %v, want 5", written, err)
	}
	if missed, late := capture.CaptureMissed(), capture.CaptureLate(); missed != 0 {
		t.Fatalf("missed %d, late %d, want no missed still", missed, late)
	}
	var area rect
	var red [2]int32
	onUI(t, func() {
		for _, window := range []uintptr{shown.window, shown.owned} {
			bounds, err := frameBounds(window)
			if err != nil {
				t.Error(err)
				return
			}
			area = union(area, bounds)
		}
		red = clientPoint(t, shown.window, 60, 200)
	})
	rows := stillRows(t, folder)
	if len(rows) != 5 {
		t.Fatalf("stills.jsonl has %d rows, want 5", len(rows))
	}
	previous := 0.0
	for index, row := range rows {
		name := fmt.Sprintf("frame-%04d.bgra", index)
		if row["outcome"] != "written" || row["frame"] != name {
			t.Fatalf("row %d: %v", index, row)
		}
		data, err := os.ReadFile(filepath.Join(folder, name))
		if err != nil {
			t.Fatal(err)
		}
		frame, err := readFrame(data)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		requested := frame.values[6]
		if requested <= previous || frame.values[7] < requested {
			t.Fatalf("%s is requested at %v ms and completed at %v ms after a still requested at %v ms", name, requested, frame.values[7], previous)
		}
		previous = requested
		ticks, err := strconv.ParseUint(row["requested"].(string), 10, 64)
		if err != nil || float64(ticks)/1e6 != requested {
			t.Fatalf("row %d is requested at %v, the frame at %v ms", index, row["requested"], requested)
		}
		at := int(red[1]-area.top)*frame.stride + int(red[0]-area.left)*4
		if pixel := frame.pixels[at : at+4]; pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 255 || pixel[3] != 255 {
			t.Fatalf("%s holds the BGRA pixel %v at the client area, want red", name, pixel)
		}
	}
	if _, err := os.Stat(filepath.Join(folder, rows[0]["colorProfile"].(string))); err != nil {
		t.Fatalf("the colour profile of the frames: %v", err)
	}
}

// A stop that comes before the planned time of the later stills requests none of them: they are missed and none is late.
// contract: platform.windows.capture.recording-counts-missed-and-late-stills
func TestAStopBeforeThePlanCountsTheStillsThatWereNotRequested(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	capture := implementation{}
	folder := t.TempDir()
	if err := capture.CaptureOpen(int(shown.window), false); err != nil {
		t.Fatal(err)
	}
	var err error
	inTestTime(testTokens.Add(1), func(token uint64) { err = capture.CaptureStart(folder, 1000, 10, 0, token) })
	if err != nil {
		t.Fatal(err)
	}
	var written int
	inTestTime(testTokens.Add(1), func(token uint64) { written, err = capture.CaptureStop(0, token) })
	if err != nil || written != 1 {
		t.Fatalf("the stop wrote %d frames, %v, want 1", written, err)
	}
	if missed, late := capture.CaptureMissed(), capture.CaptureLate(); missed != 9 || late != 0 {
		t.Fatalf("missed %d, late %d, want 9 and 0", missed, late)
	}
	rows := stillRows(t, folder)
	if len(rows) != 10 || rows[1]["outcome"] != "not-requested" || rows[1]["requested"] != nil {
		t.Fatalf("stills.jsonl: %v", rows)
	}
}

// The clock of the recordings is the monotonic clock of the records in milliseconds.
// contract: platform.windows.capture.recording-writes-its-frames
func TestTheCaptureClockIsTheClockOfTheRecords(t *testing.T) {
	holdDesktop(t)
	before, err := implementation{}.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	clock := implementation{}.CaptureClock()
	after, err := implementation{}.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if clock < float64(before)/1e6 || clock > float64(after)/1e6 {
		t.Fatalf("capture clock %v ms is outside %v..%v ms", clock, float64(before)/1e6, float64(after)/1e6)
	}
}

// The hold of a new window leaves its show off the screen, the wait answers that window, and the start of its recording shows it and
// takes still 0 of it.
// contract: platform.windows.capture.recording-holds-a-new-window
func TestTheRecordingOfANewWindowShowsTheHeldWindow(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	capture := implementation{}
	if err := capture.CaptureHoldNewWindow(); err != nil {
		t.Fatal(err)
	}
	var window uintptr
	onUI(t, func() {
		window = colourWindow(t, testRed, wsOverlappedWindow, 0, 140, 140, 320, 240)
		if err := capture.ShowWindow(platform.Window(window)); err != nil {
			t.Error(err)
		}
	})
	t.Cleanup(func() { onUI(t, func() { destroyTestWindow(t, window) }) })
	if visible, _, _ := procIsWindowVisible.Call(window); visible != 0 {
		t.Fatal("the held show put the window on the screen")
	}
	var number int
	var err error
	inTestTime(testTokens.Add(1), func(token uint64) { number, err = capture.CaptureWaitNewWindow(token) })
	if err != nil || number != int(window) {
		t.Fatalf("the wait answered %d, %v, want the held window %d", number, err, window)
	}
	folder := t.TempDir()
	if err := capture.CaptureOpen(number, false); err != nil {
		t.Fatal(err)
	}
	begun := capture.CaptureClock()
	inTestTime(testTokens.Add(1), func(token uint64) { err = capture.CaptureStart(folder, 20, 0, 2, token) })
	if err != nil {
		t.Fatal(err)
	}
	if visible, _, _ := procIsWindowVisible.Call(window); visible == 0 {
		t.Fatal("the start of the recording did not show the held window")
	}
	var written int
	inTestTime(testTokens.Add(1), func(token uint64) { written, err = capture.CaptureStop(begun+20, token) })
	if err != nil || written != 2 {
		t.Fatalf("the stop wrote %d frames, %v, want 2", written, err)
	}
	// encoding/json reads a number of stills.jsonl as float64, which holds a window handle exactly.
	took, isList := stillRows(t, folder)[0]["windows"].([]any)
	if !isList || len(took) != 1 || took[0] != float64(window) {
		t.Fatalf("still 0 took %v, want the held window %d", took, window)
	}
}

// The end of the wait for a held window ends the hold: the wait fails with that end, and a later show is not held.
// contract: platform.windows.capture.recording-holds-a-new-window
func TestTheEndOfTheWaitForANewWindowEndsTheHold(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	capture := implementation{}
	if err := capture.CaptureHoldNewWindow(); err != nil {
		t.Fatal(err)
	}
	token := testTokens.Add(1)
	capture.CaptureEndWait(token, "the end of the test")
	if _, err := capture.CaptureWaitNewWindow(token); err == nil || err.Error() != "no new window was shown before the end of the test" {
		t.Fatalf("the wait answered %v", err)
	}
	// The release runs as a step of the UI thread, so a later step finds the hold ended.
	var window uintptr
	onUI(t, func() {})
	onUI(t, func() {
		window = colourWindow(t, testRed, wsOverlappedWindow, 0, 140, 140, 320, 240)
		if err := capture.ShowWindow(platform.Window(window)); err != nil {
			t.Error(err)
		}
	})
	t.Cleanup(func() { onUI(t, func() { destroyTestWindow(t, window) }) })
	if visible, _, _ := procIsWindowVisible.Call(window); visible == 0 {
		t.Fatal("a show after the end of the hold was held")
	}
}
