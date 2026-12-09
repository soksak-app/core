//go:build windows

package windows

import (
	"bytes"
	"image"
	"image/color"
	"image/png"
	"testing"
)

// The blur of a region has the width of the blur of Linux: the box of W3C Filter Effects for 3 CSS pixels times the zoom times the
// DPI scale.
// contract: platform.windows.document.background-is-a-blurred-still
func TestTheBlurOfARegionHasTheBoxOfLinux(t *testing.T) {
	for _, each := range []struct {
		zoom      float64
		dpi       uint32
		deviation float64
		box       int
	}{{0, 96, 3, 6}, {1, 96, 3, 6}, {1.5, 96, 4.5, 8}, {1.5, 144, 6.75, 13}, {0.25, 96, 0.75, 1}} {
		if got := blurDeviation(each.zoom, each.dpi); got != each.deviation {
			t.Fatalf("zoom %v at %d DPI: deviation %v, want %v", each.zoom, each.dpi, got, each.deviation)
		}
		if got := blurBoxWidth(each.deviation); got != each.box {
			t.Fatalf("deviation %v: box %d, want %d", each.deviation, got, each.box)
		}
	}
	if got := blurBoxWidth(0.2); got != 0 {
		t.Fatalf("deviation 0.2: box %d, want none", got)
	}
}

// A blur spreads a point symmetrically within three boxes and keeps a flat image.
// contract: platform.windows.document.background-is-a-blurred-still
func TestABlurSpreadsAPointAndKeepsAFlatImage(t *testing.T) {
	const side = 9
	flat := bytes.Repeat([]byte{200, 100, 50, 255}, side*side)
	blurPixels(flat, side, side, 1.5)
	if !bytes.Equal(flat, bytes.Repeat([]byte{200, 100, 50, 255}, side*side)) {
		t.Fatal("a flat image changed")
	}
	point := make([]byte, side*side*4)
	for index := 3; index < len(point); index += 4 {
		point[index] = 255
	}
	center := (4*side + 4) * 4
	point[center], point[center+1], point[center+2] = 255, 255, 255
	// deviation 1.5 gives a box of 3 pixels, so the point reaches 3 pixels each way.
	blurPixels(point, side, side, 1.5)
	at := func(x, y int) byte { return point[(y*side+x)*4] }
	if at(4, 4) == 0 || at(4, 4) == 255 {
		t.Fatalf("the center is %d after the blur", at(4, 4))
	}
	if at(4, 3) == 0 || at(4, 3) != at(3, 4) || at(4, 3) != at(5, 4) || at(4, 3) != at(4, 5) {
		t.Fatalf("the neighbours are %d %d %d %d", at(4, 3), at(3, 4), at(5, 4), at(4, 5))
	}
	if at(4, 1) == 0 || at(0, 0) != 0 || at(4, 0) != 0 {
		t.Fatalf("the reach is wrong: (4,1) %d, (0,0) %d, (4,0) %d", at(4, 1), at(0, 0), at(4, 0))
	}
	for index := 3; index < len(point); index += 4 {
		if point[index] != 255 {
			t.Fatalf("the alpha of pixel %d is %d", index/4, point[index])
		}
	}
}

// A still decodes a PNG of WebView2 into premultiplied BGRA rows, top row first.
// contract: platform.windows.document.background-is-a-blurred-still
func TestAStillIsThePremultipliedBGRAOfItsPNG(t *testing.T) {
	picture := image.NewNRGBA(image.Rect(0, 0, 2, 1))
	picture.SetNRGBA(0, 0, color.NRGBA{R: 10, G: 20, B: 30, A: 255})
	picture.SetNRGBA(1, 0, color.NRGBA{R: 200, G: 100, B: 0, A: 128})
	var encoded bytes.Buffer
	if err := png.Encode(&encoded, picture); err != nil {
		t.Fatal(err)
	}
	still, err := stillOfPNG(encoded.Bytes())
	if err != nil {
		t.Fatal(err)
	}
	if still.width != 2 || still.height != 1 {
		t.Fatalf("the still is %dx%d", still.width, still.height)
	}
	want := []byte{30, 20, 10, 255, 0, 50, 100, 128}
	if !bytes.Equal(still.pixels, want) {
		t.Fatalf("the pixels are %v, want %v", still.pixels, want)
	}
	if _, err := stillOfPNG([]byte("no png")); err == nil {
		t.Fatal("a text decoded as a still")
	}
}

// The background shows its still in an opaque child window of the class soksak-document-blur above every other child of the region,
// covering it, and disabling destroys that window; a region without its controller shows nothing until its still arrives.
// contract: platform.windows.document.background-is-a-blurred-still
func TestTheBackgroundOfARegionIsAWindowAboveItsWebView(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	procShowWindow.Call(uintptr(window), swShowNoActivate)
	host := testSurface(t, window)
	if err := placeSurface(windowPointer(host), 0, 0, 200, 100); err != nil {
		t.Fatal(err)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	document, _ := testRegion(t, host, "background")
	view := pointerWindow(document)
	if err := placeDocument(document, 10, 10, 10, 10, true); err != nil {
		t.Fatal(err)
	}
	if err := setDocumentBackground(document, true); err != nil {
		t.Fatal(err)
	}
	if blur := documentBlurWindow(view); blur != 0 {
		t.Fatalf("a region without a still shows the blur window %#x", blur)
	}
	if err := showDocumentStill(view, documentStill{width: 2, height: 2, pixels: bytes.Repeat([]byte{0, 0, 255, 255}, 4)}); err != nil {
		t.Fatal(err)
	}
	blur := documentBlurWindow(view)
	if blur == 0 {
		t.Fatal("the still has no window")
	}
	if class := windowClassName(t, blur); class != "soksak-document-blur" {
		t.Fatalf("the blur window has the class %q", class)
	}
	if visible, _, _ := procIsWindowVisible.Call(blur); visible == 0 {
		t.Fatal("the blur window is hidden")
	}
	if top, _, _ := procGetWindow.Call(view, gwChild); top != blur {
		t.Fatalf("the top child of the region is %#x, want the blur window %#x", top, blur)
	}
	if got, want := frameIn(t, blur, view), frameIn(t, view, view); got != want {
		t.Fatalf("the blur window lies at %+v, want the region %+v", got, want)
	}
	if err := setDocumentBackground(document, false); err != nil {
		t.Fatal(err)
	}
	if exists, _, _ := procIsWindow.Call(blur); exists != 0 {
		t.Fatal("disabling kept the blur window")
	}
	if err := showDocumentStill(view, documentStill{width: 1, height: 1, pixels: []byte{0, 0, 0, 255}}); err != nil {
		t.Fatal(err)
	}
	if blur := documentBlurWindow(view); blur != 0 {
		t.Fatal("a still after the disabling was shown")
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}

// While a still covers a region its web view is hidden: the browser window of a windowed WebView2 is a child that this host does not
// create, so a sibling above it covers it only when that child clips its siblings, which WebView2 does not promise; a hidden web view is
// not rendered, which leaves the still the only painter of the region. Disabling shows the web view again with its window.
// contract: platform.windows.document.background-is-a-blurred-still
func TestAStillHidesTheWebViewOfItsRegion(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	procShowWindow.Call(uintptr(window), swShowNoActivate)
	host := testSurface(t, window)
	if err := placeSurface(windowPointer(host), 0, 0, 200, 100); err != nil {
		t.Fatal(err)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	document, _ := testRegion(t, host, "background-hides")
	view := pointerWindow(document)
	region, err := regionOf(view, "test")
	if err != nil {
		t.Fatal(err)
	}
	if err := placeDocument(document, 10, 10, 10, 10, true); err != nil {
		t.Fatal(err)
	}
	if !webViewShown(view, region) {
		t.Fatal("a shown region without a still hides its web view")
	}
	if err := setDocumentBackground(document, true); err != nil {
		t.Fatal(err)
	}
	if !webViewShown(view, region) {
		t.Fatal("the web view was hidden before its still arrived")
	}
	if err := showDocumentStill(view, documentStill{width: 1, height: 1, pixels: []byte{0, 0, 0, 255}}); err != nil {
		t.Fatal(err)
	}
	if webViewShown(view, region) {
		t.Fatal("the web view shows under its still")
	}
	if err := placeDocument(document, 10, 10, 10, 10, true); err != nil {
		t.Fatal(err)
	}
	if webViewShown(view, region) {
		t.Fatal("placing the region showed the web view under its still")
	}
	if err := setDocumentBackground(document, false); err != nil {
		t.Fatal(err)
	}
	if !webViewShown(view, region) {
		t.Fatal("disabling kept the web view hidden")
	}
	if err := placeDocument(document, 10, 10, 10, 10, false); err != nil {
		t.Fatal(err)
	}
	if webViewShown(view, region) {
		t.Fatal("a hidden region shows its web view")
	}
	if err := closeDocument(document); err != nil {
		t.Fatal(err)
	}
}
