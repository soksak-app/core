//go:build diagnostics

package tests

import (
	"strings"
	"testing"
)

// capture --covered turns on the covered drawing of the window, waits through a watch of host.window until each visible image
// region presents a frame of that drawing, naming the region that it waits for, writes the still, prints its path and turns the
// covered drawing off.
// contract: cli.diagnostics.capture-covered-draws-until-the-still
func TestCaptureCoveredWaitsForTheRegionsAndEndsTheCoveredDrawing(t *testing.T) {
	player := playCase(t, "sok-capture-covered")
	code, stdout, stderr := run("capture", "--window", "main", "--covered", "--config-dir", player.configDir)
	if code != 0 || stdout != "{\n  \"path\": \"/config/captures/still-main-1.png\"\n}\n" ||
		stderr != "sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing)\n" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
	want := "status.get,diagnostics.window.draw-covered,status.watch,status.get,status.unwatch,diagnostics.capture.still,diagnostics.window.draw-covered"
	if got := strings.Join(player.methods(), ","); got != want {
		t.Fatalf("methods %s, want %s", got, want)
	}
}

// A still that fails after the regions drew still ends the covered drawing, and the command ends with the error of the still.
// contract: cli.diagnostics.capture-covered-draws-until-the-still
func TestCaptureCoveredEndsTheCoveredDrawingAfterAFailure(t *testing.T) {
	player := playCase(t, "sok-capture-covered-failure")
	code, stdout, stderr := run("capture", "--window", "main", "--covered", "--config-dir", player.configDir)
	if code != 1 || stdout != "" || stderr != "sok: still capture did not answer before the window closed (1005)\n" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
	if got := player.methods(); len(got) == 0 || got[len(got)-1] != "diagnostics.window.draw-covered" {
		t.Fatalf("methods %v end without the end of the covered drawing", got)
	}
}

// While capture --covered waits, it names each visible image region that it waits for and why on its standard error, once when the
// wait starts and again at each change of that set; a change of host.window that leaves the set as it was writes nothing. A region
// that keeps the frame it held before the covered drawing keeps the wait open until it presents another one.
// contract: cli.diagnostics.capture-covered-names-the-regions-it-waits-for
func TestCaptureCoveredNamesTheRegionsThatItWaitsFor(t *testing.T) {
	player := playCase(t, "sok-capture-covered-waiting")
	code, stdout, stderr := run("capture", "--window", "main", "--covered", "--config-dir", player.configDir)
	want := "sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing), tab-3/raster (it has presented no frame)\n" +
		"sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing)\n"
	if code != 0 || stdout != "{\n  \"path\": \"/config/captures/still-main-1.png\"\n}\n" || stderr != want {
		t.Fatalf("code %d stdout %q stderr %q, want stderr %q", code, stdout, stderr, want)
	}
	want = "status.get,diagnostics.window.draw-covered,status.watch,status.get,status.unwatch,diagnostics.capture.still,diagnostics.window.draw-covered"
	if got := strings.Join(player.methods(), ","); got != want {
		t.Fatalf("methods %s, want %s", got, want)
	}
}
