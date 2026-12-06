// The title bar height of the windows module (src/windows.go) that a surface preparation carries
// (docs/spec/native-surfaces.md#title-bar-height). Both hosts reject the same value with the same sentence before they start the
// layout transaction.
package host_test

import (
	"encoding/json"
	"math"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// titlebarRequest is a surface synchronization request in the form that the page sends. JSON cannot carry NaN and infinity.
func titlebarRequest(t *testing.T, titlebar string) host.SyncRequest {
	t.Helper()
	var request host.SyncRequest
	if err := json.Unmarshal([]byte(`{"settled":true,"surfaces":[],"titlebar":`+titlebar+`}`), &request); err != nil {
		t.Fatalf("the sync request fixture is not JSON: %v", err)
	}
	return request
}

// contract: surfaces.sync.titlebar.accepts-heights-in-range
func TestSyncRequestAcceptsTitlebarHeightsInRange(t *testing.T) {
	for _, height := range []string{"32", "40", "54", "54.5", "108", "200"} {
		if _, err := host.CheckSyncRequest(titlebarRequest(t, height), map[string]host.SurfaceComposition{}, map[string]string{}); err != nil {
			t.Fatalf("a sync request with title bar %s was refused: %v", height, err)
		}
	}
}

// contract: surfaces.sync.titlebar.rejects-other-heights
func TestSyncRequestRejectsOtherTitlebarHeights(t *testing.T) {
	const want = "title bar height must be a finite number from 32 through 200 points"
	for _, height := range []string{"31.99", "0", "-1", "-40", "200.01", "1e300"} {
		_, err := host.CheckSyncRequest(titlebarRequest(t, height), map[string]host.SurfaceComposition{}, map[string]string{})
		if err == nil || err.Error() != want {
			t.Fatalf("the sync check returned %v for title bar %s before the layout began, want %q", err, height, want)
		}
	}
	for _, height := range []float64{math.NaN(), math.Inf(1), math.Inf(-1)} {
		if err := host.ValidateTitlebarHeight(height); err == nil || err.Error() != want {
			t.Fatalf("%v was rejected with %v, want %q", height, err, want)
		}
	}
}

// contract: page.start.titlebar-follows-frame-factor
func TestStartTitlebarFollowsFrameFactor(t *testing.T) {
	steps := []float64{0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3}
	rows := []float64{38, 38, 38, 38, 38, 38, 40, 45, 54, 63, 72, 90, 108}
	for i, factor := range steps {
		got, err := host.StartTitlebarHeight(host.Record{"textSize": factor})
		if err != nil || got != rows[i] {
			t.Fatalf("textSize %v gave %v, %v; want %v", factor, got, err, rows[i])
		}
	}
	if got, err := host.StartTitlebarHeight(host.Record{}); err != nil || got != 38 {
		t.Fatalf("no textSize gave %v, %v; want 38", got, err)
	}
	for _, c := range []struct {
		value any
		want  string
	}{
		{"1.5", "common setting textSize must be a number, not a string"},
		{nil, "common setting textSize must be a number, not null"},
		{true, "common setting textSize must be a number, not a boolean"},
		{0.25, "common setting textSize must be from 0.5 through 3"},
		{4.0, "common setting textSize must be from 0.5 through 3"},
	} {
		if _, err := host.StartTitlebarHeight(host.Record{"textSize": c.value}); err == nil || err.Error() != c.want {
			t.Fatalf("textSize %#v returned %v, want %q", c.value, err, c.want)
		}
	}
}
