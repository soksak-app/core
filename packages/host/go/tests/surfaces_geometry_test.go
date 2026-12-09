package host_test

import (
	"encoding/json"
	"math"
	"reflect"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// viewStart is the start values of a view surface whose tab recorded no directory, whose plugin has no diagnostic declaration
// and which is a tab view, so its section is null.
func viewStart() *host.ViewStart {
	return &host.ViewStart{Origin: json.RawMessage(`{"directory":null}`), Diagnostics: json.RawMessage(`null`), Section: json.RawMessage(`null`), Dialog: json.RawMessage(`null`), Process: "plugin"}
}

// contract: surfaces-geometry.rect.accepts-zero-size, surfaces-geometry.rect.rejects-negative-size, surfaces-geometry.rect.rejects-non-finite
func TestValidateRectRejectsNegativeAndNonFiniteSizes(t *testing.T) {
	if err := host.ValidateRect("surface", 0, 0, 0, 10); err != nil {
		t.Fatalf("zero-sized hidden surface should remain valid: %v", err)
	}
	if err := host.ValidateRect("surface", 0, 0, -1, 10); err == nil {
		t.Fatal("negative surface width must be rejected instead of clamped")
	}
	if err := host.ValidateRect("surface", 0, 0, math.NaN(), 10); err == nil {
		t.Fatal("non-finite surface width must be rejected")
	}
}

// contract: surfaces-geometry.sync.rejects-surface-rect-before-layout
func TestSyncRequestCheckRejectsAnInvalidSurfaceRectangle(t *testing.T) {
	dom := host.SurfaceComposition{Kind: "view", Page: "ui/page.html", Regions: []host.SurfaceRegion{{Name: "page", Kind: "document", Input: "native"}}, Overlays: []string{}}
	valid := host.Surface{ID: "tab-1", Layer: 10, Visible: true, Plugin: "page", Composition: dom, Start: viewStart(), Rect: host.Rect{W: 10, H: 10}}
	held := map[string]host.SurfaceComposition{"tab-1": dom}
	plugins := map[string]string{"tab-1": "page"}
	if _, err := host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{valid}}, held, plugins); err != nil {
		t.Fatalf("a valid sync request was refused: %v", err)
	}
	negative := host.Surface{ID: "tab-2", Layer: 10, Visible: true, Plugin: "page", Composition: dom, Start: viewStart(), Rect: host.Rect{W: -1, H: 10}}
	_, err := host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{valid, negative}}, held, plugins)
	if want := `surface "tab-2" geometry must not have a negative size`; err == nil || err.Error() != want {
		t.Fatalf("the sync check returned %v before the layout began, want %q", err, want)
	}
	nonFinite := host.Surface{ID: "tab-3", Layer: 10, Visible: true, Plugin: "page", Composition: dom, Start: viewStart(), Rect: host.Rect{X: math.Inf(1), W: 10, H: 10}}
	_, err = host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{nonFinite}}, held, plugins)
	if want := `surface "tab-3" geometry must contain finite numbers`; err == nil || err.Error() != want {
		t.Fatalf("the sync check returned %v before the layout began, want %q", err, want)
	}
}

// contract: surface-host.a-surface-without-a-layer-is-refused
func TestASurfaceWithoutALayerOfItsSeatIsRefused(t *testing.T) {
	dom := host.SurfaceComposition{Kind: "view", Page: "ui/page.html", Regions: []host.SurfaceRegion{{Name: "page", Kind: "document", Input: "native"}}, Overlays: []string{}}
	held := map[string]host.SurfaceComposition{"tab-1": dom}
	plugins := map[string]string{"tab-1": "page"}
	// The surface is read from the request as the host reads it, so a surface without the member has none.
	surfaceOf := func(layer string) host.Surface {
		var surface host.Surface
		if err := json.Unmarshal([]byte(`{"id":"tab-1","visible":true,"plugin":"page","w":10,"h":10`+layer+`}`), &surface); err != nil {
			t.Fatal(err)
		}
		surface.Composition, surface.Start = dom, viewStart()
		return surface
	}
	for _, layer := range []string{`,"layer":10`, `,"layer":20`, `,"layer":30`} {
		request := host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surfaceOf(layer)}}
		if _, err := host.CheckSyncRequest(request, held, plugins); err != nil {
			t.Fatalf("the surface with %s was refused: %v", layer, err)
		}
	}
	for _, layer := range []string{``, `,"layer":0`, `,"layer":15`, `,"layer":40`} {
		request := host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surfaceOf(layer)}}
		_, err := host.CheckSyncRequest(request, held, plugins)
		if want := "surface tab-1 needs the layer 10, 20 or 30"; err == nil || err.Error() != want {
			t.Fatalf("the sync check of the surface with %q returned %v, want %q", layer, err, want)
		}
	}
}

// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
func TestASurfaceWithARaiseBelowZeroOrNotWholeIsRefused(t *testing.T) {
	dom := host.SurfaceComposition{Kind: "view", Page: "ui/page.html", Regions: []host.SurfaceRegion{{Name: "page", Kind: "document", Input: "native"}}, Overlays: []string{}}
	held := map[string]host.SurfaceComposition{"tab-1": dom}
	plugins := map[string]string{"tab-1": "page"}
	// The surface is read from the request as the host reads it, so a surface without the member has none.
	surfaceOf := func(raise string) (host.Surface, error) {
		var surface host.Surface
		err := json.Unmarshal([]byte(`{"id":"tab-1","layer":20,"visible":true,"plugin":"page","w":10,"h":10`+raise+`}`), &surface)
		surface.Composition, surface.Start = dom, viewStart()
		return surface, err
	}
	for _, raise := range []string{``, `,"raise":0`, `,"raise":7`} {
		surface, err := surfaceOf(raise)
		if err == nil {
			_, err = host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surface}}, held, plugins)
		}
		if err != nil {
			t.Fatalf("the surface with %q was refused: %v", raise, err)
		}
	}
	for _, raise := range []string{`,"raise":-1`, `,"raise":1.5`} {
		surface, err := surfaceOf(raise)
		if err == nil {
			_, err = host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surface}}, held, plugins)
		}
		if want := "surface tab-1 needs a raise of 0 or more"; err == nil || err.Error() != want {
			t.Fatalf("the sync check of the surface with %q returned %v, want %q", raise, err, want)
		}
	}
}

// contract: surfaces-geometry.sync.rejects-overlay-rect-before-layout
func TestSyncRequestCheckRejectsAnInvalidWindowOverlayRectangle(t *testing.T) {
	hidden, cut, whole := false, true, false
	request := host.SyncRequest{Settled: true, Titlebar: 40, Overlays: []host.WindowOverlayRequest{{X: 1, Y: 2, W: 3, H: 4, Cut: &cut}, {X: 5, Y: 6, W: 7, H: 8, Visible: &hidden, Cut: &whole}}}
	overlays, err := host.CheckSyncRequest(request, map[string]host.SurfaceComposition{}, map[string]string{})
	if err != nil {
		t.Fatalf("a valid sync request was refused: %v", err)
	}
	if want := []platform.WindowOverlay{{X: 1, Y: 2, W: 3, H: 4, Visible: true, Cut: true}, {X: 5, Y: 6, W: 7, H: 8}}; !reflect.DeepEqual(overlays, want) {
		t.Fatalf("overlays %v, want %v", overlays, want)
	}
	uncut := request
	uncut.Overlays = []host.WindowOverlayRequest{{X: 1, Y: 2, W: 3, H: 4}}
	_, err = host.CheckSyncRequest(uncut, map[string]host.SurfaceComposition{}, map[string]string{})
	if want := "window overlay needs cut"; err == nil || err.Error() != want {
		t.Fatalf("the sync check of an overlay without cut returned %v, want %q", err, want)
	}
	request.Overlays = append(request.Overlays, host.WindowOverlayRequest{W: 3, H: -4, Cut: &cut})
	_, err = host.CheckSyncRequest(request, map[string]host.SurfaceComposition{}, map[string]string{})
	if want := "window overlay geometry must not have a negative size"; err == nil || err.Error() != want {
		t.Fatalf("the sync check returned %v before the layout began, want %q", err, want)
	}
}

// contract: surfaces-geometry.sync.plugin
func TestSyncRequestCheckRequiresTheSamePluginOfEachSurface(t *testing.T) {
	document := host.SurfaceComposition{Kind: "view", Page: "ui/page.html", Regions: []host.SurfaceRegion{{Name: "page", Kind: "document", Input: "native"}}, Overlays: []string{}}
	surface := host.Surface{ID: "tab-1", Layer: 10, Visible: true, Plugin: "page", Composition: document, Start: viewStart(), Rect: host.Rect{W: 10, H: 10}}
	held := map[string]host.SurfaceComposition{"tab-1": document}
	if _, err := host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surface}}, held, map[string]string{"tab-1": "page"}); err != nil {
		t.Fatalf("a held surface with the same plugin was refused: %v", err)
	}
	_, err := host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surface}}, held, map[string]string{"tab-1": "other"})
	if want := `surface "tab-1" changed its composition declaration`; err == nil || err.Error() != want {
		t.Fatalf("the sync check returned %v for a changed plugin, want %q", err, want)
	}
	surface.Plugin = ""
	_, err = host.CheckSyncRequest(host.SyncRequest{Settled: true, Titlebar: 40, Surfaces: []host.Surface{surface}}, map[string]host.SurfaceComposition{}, map[string]string{})
	if want := `surface "tab-1" requires its plugin`; err == nil || err.Error() != want {
		t.Fatalf("the sync check returned %v for a surface without a plugin, want %q", err, want)
	}
}
