//go:build windows && diagnostics

package windows

import (
	"encoding/json"
	"fmt"
	"math"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var procPtInRegion = gdi32.NewProc("PtInRegion")

// inWindowRegion tells whether the point x, y in the pixels of window lies in its window region.
func inWindowRegion(t *testing.T, window uintptr, x, y int32) bool {
	t.Helper()
	region, _, err := procCreateRectRgn.Call(0, 0, 0, 0)
	if region == 0 {
		t.Fatalf("a region was not created: %v", err)
	}
	defer procDeleteObject.Call(region)
	procGetWindowRgn.Call(window, region)
	inside, _, _ := procPtInRegion.Call(region, uintptr(x), uintptr(y))
	return inside != 0
}

// contract: platform.windows.document-region.diagnostic-viewport-marker
func TestADiagnosticRegionShowsItsViewportMarkerAboveItsController(t *testing.T) {
	marker, ok := any(implementation{}).(interface {
		SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error)
	})
	if !ok {
		t.Fatal("the platform has no viewport marker")
	}
	holdDesktop(t)
	surface := testRegionHost(t)
	host := pointerWindow(surface)
	showRegionHost(t, surface)
	directory := t.TempDir()
	browser := &regionBrowser{}
	endRegionEnvironment(t, directory, browser)
	states := &regionStates{}
	document, err := implementation{}.CreateDocument(surface, platform.DocumentOptions{Directory: directory, Plugin: "probe", Label: "probe"},
		func(text string) {
			var state regionState
			if err := json.Unmarshal([]byte(text), &state); err != nil {
				panic(fmt.Sprintf("the state of the region is not JSON: %v: %s", err, text))
			}
			states.last = state
			states.all = append(states.all, state)
		})
	if err != nil {
		t.Fatal(err)
	}
	region := documentRegionOf(document)
	implementation{}.PlaceDocument(document, 10, 20, 30, 40, true)
	if !(implementation{}).LoadDocument(document, fixtureAddress(t, "region-edge.html")) {
		t.Fatal("the region refused a file address")
	}
	states.wait(t, "the load of the edge page", func(s regionState) bool { return s.Title == "edge" && !s.Loading })
	browser.hold(t, region)
	controller := childrenFromTop(host)
	for range 2 {
		color, width, err := marker.SetDocumentViewportMarker(document, true)
		if err != nil || color != [3]uint8{0, 255, 255} || width != 2 {
			t.Fatalf("the start of the marker answered %v, %v, %v", color, width, err)
		}
	}
	children := childrenFromTop(host)
	if len(children) != len(controller)+1 {
		t.Fatalf("the host holds %d child windows after two starts of the marker, want %d", len(children), len(controller)+1)
	}
	line := children[0]
	bounds := regionScreenBounds(t, region)
	if frame, err := windowRect(line); err != nil || frame != bounds {
		t.Errorf("the marker lies at %+v (%v), want the bounds of the region %+v", frame, err, bounds)
	}
	dpi, _, _ := procGetDpiForWindow.Call(host)
	border := int32(math.Round(2 * float64(dpi) / 96))
	width, height := bounds.right-bounds.left, bounds.bottom-bounds.top
	for _, point := range []struct {
		x, y   int32
		inside bool
	}{{0, 0, true}, {border - 1, height / 2, true}, {width - 1, height - 1, true}, {border, height / 2, false},
		{width / 2, height / 2, false}, {width / 2, border, false}} {
		if inside := inWindowRegion(t, line, point.x, point.y); inside != point.inside {
			t.Errorf("the point %d, %d of the marker lies in its window region: %v, want %v", point.x, point.y, inside, point.inside)
		}
	}
	origin := [2]int32{}
	procClientToScreen.Call(host, uintptr(unsafe.Pointer(&origin)))
	row := printedRow(t, host, bounds.top-origin[1]+height/2, bounds.right-origin[0])
	left := bounds.left - origin[0]
	if row[left] != [3]uint8{0, 255, 255} || !gray(row[left+border+1], 0, 15) {
		t.Errorf("the left edge of the region shows %v and then %v, want cyan and then the black page", row[left], row[left+border+1])
	}
	implementation{}.PlaceDocument(document, 10, 20, 30, 40, false)
	if isShown(line) {
		t.Error("the marker of a hidden region shows")
	}
	if _, _, err := marker.SetDocumentViewportMarker(document, false); err != nil {
		t.Fatalf("the stop of the marker: %v", err)
	}
	if exists, _, _ := procIsWindow.Call(line); exists != 0 {
		t.Error("the stop of the marker left its window")
	}
	if _, _, err := marker.SetDocumentViewportMarker(nil, false); err != nil {
		t.Errorf("the stop of the marker of a region that is gone: %v", err)
	}
	if _, _, err := marker.SetDocumentViewportMarker(document, true); err != nil {
		t.Fatal(err)
	}
	line = childrenFromTop(host)[0]
	implementation{}.CloseDocument(document)
	if exists, _, _ := procIsWindow.Call(line); exists != 0 {
		t.Error("the close of the region left its marker")
	}
}

// contract: platform.windows.document-region.diagnostic-covered-drawing
func TestADiagnosticBuildDrawsEveryRegionWhileItsWindowIsCovered(t *testing.T) {
	covered, ok := any(implementation{}).(interface {
		DrawDocumentsCovered(window platform.Window, draw bool) error
	})
	if !ok {
		t.Fatal("the platform has no covered drawing of the document regions")
	}
	window := platform.Window(testWindow(t))
	for _, draw := range []bool{true, false} {
		if err := covered.DrawDocumentsCovered(window, draw); err != nil {
			t.Errorf("the covered drawing %v: %v", draw, err)
		}
	}
	if regionBrowserArguments != "--disable-features=CalculateNativeWinOcclusion" {
		t.Errorf("the environments of the regions take the browser arguments %q", regionBrowserArguments)
	}
}
