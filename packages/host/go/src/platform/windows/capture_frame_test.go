//go:build windows && diagnostics

package windows

import (
	"bytes"
	"image"
	"image/png"
	"regexp"
	"testing"
)

// filledImage is a picture of width × height pixels that all hold the premultiplied BGRA pixel.
func filledImage(width, height int, pixel [4]byte) stillImage {
	still := stillImage{width: width, height: height, pixels: make([]byte, width*height*4)}
	for index := 0; index < width*height; index++ {
		copy(still.pixels[index*4:], pixel[:])
	}
	return still
}

// pixelOf is the premultiplied BGRA pixel of still at (x, y).
func pixelOf(still stillImage, x, y int) [4]byte {
	return [4]byte(still.pixels[(y*still.width+x)*4:][:4])
}

// A window in front covers the window behind it, a translucent pixel is drawn over the pixel behind it, and a pixel of the
// rectangle that no window covers is transparent.
// contract: platform.windows.capture.still-composes-windows-front-to-back
func TestAStillDrawsItsWindowsFromTheBackToTheFront(t *testing.T) {
	area := rect{left: 100, top: 50, right: 110, bottom: 60}
	back := stillLayer{x: 100, y: 50, image: filledImage(6, 6, [4]byte{0, 0, 255, 255})}
	front := stillLayer{x: 103, y: 53, image: filledImage(6, 6, [4]byte{255, 0, 0, 255})}
	half := stillLayer{x: 100, y: 50, image: filledImage(2, 2, [4]byte{0, 128, 0, 128})}
	still := composeStill(area, []stillLayer{half, front, back})
	for _, test := range []struct {
		x, y int
		want [4]byte
	}{
		{2, 2, [4]byte{0, 0, 255, 255}},
		{4, 4, [4]byte{255, 0, 0, 255}},
		{8, 8, [4]byte{255, 0, 0, 255}},
		{0, 0, [4]byte{0, 128, 127, 255}},
		{9, 0, [4]byte{0, 0, 0, 0}},
	} {
		if got := pixelOf(still, test.x, test.y); got != test.want {
			t.Errorf("the pixel at %d, %d is %v, want %v", test.x, test.y, got, test.want)
		}
	}
}

// The PNG holds the colours of the still with straight alpha and names its colour space by the profile in an iCCP chunk after its
// header; a still without a profile has no PNG.
// contract: platform.windows.capture.still-png-names-its-profile
func TestTheStillPNGHoldsThePixelsAndTheProfile(t *testing.T) {
	still := filledImage(2, 1, [4]byte{0, 0, 255, 255})
	copy(still.pixels[4:], []byte{0, 64, 0, 128})
	profile := []byte("an ICC profile of a display")
	data, err := stillPNG(still, profile)
	if err != nil {
		t.Fatal(err)
	}
	if got := iccProfileOf(t, data); !bytes.Equal(got, profile) {
		t.Fatalf("the PNG names the profile %q, want %q", got, profile)
	}
	decoded, err := png.Decode(bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	// A picture with a translucent pixel is an RGBA PNG, which image/png decodes with its straight samples.
	picture, ok := decoded.(*image.NRGBA)
	if !ok {
		t.Fatalf("the PNG decodes as %T, want RGBA samples", decoded)
	}
	if want := []byte{255, 0, 0, 255, 0, 128, 0, 128}; !bytes.Equal(picture.Pix[:8], want) {
		t.Fatalf("the PNG pixels are %v, want %v", picture.Pix[:8], want)
	}
	if _, err := stillPNG(still, nil); err == nil {
		t.Fatal("a still without a colour profile was encoded")
	}
}

// contract: platform.windows.capture.still-png-names-its-profile
func TestTheProfileFileIsNamedByItsDigest(t *testing.T) {
	name := profileName([]byte("an ICC profile of a display"))
	if !regexp.MustCompile(`^color-[0-9a-f]{16}\.icc$`).MatchString(name) {
		t.Fatalf("profile file name %q", name)
	}
	if profileName([]byte("another profile")) == name {
		t.Fatal("two profiles have one file name")
	}
}
