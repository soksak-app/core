//go:build windows && diagnostics

package windows

// The images of the stills of Windows without a call of the system: the composition of the windows of a still into one image and
// the PNG of a still with the ICC profile of its display (capture.go).

import (
	"bytes"
	"compress/zlib"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"hash/crc32"
	"image"
	"image/png"
)

// stillImage is a picture in pixels of the screen: BGRA rows of width × 4 bytes with premultiplied alpha, the layout of
// DXGI_FORMAT_B8G8R8A8_UNORM that the frames of Windows.Graphics.Capture hold.
type stillImage struct {
	width, height int
	pixels        []byte
}

// stillLayer is the picture of one window of a still and the place of its top left corner on the screen, in pixels.
type stillLayer struct {
	x, y  int
	image stillImage
}

// composeStill draws layers, given from the front to the back, from the back to the front into one picture of area, the rectangle of
// the screen that the still holds: a pixel of a window over another is drawn with the operator over of premultiplied alpha, and a
// pixel that no window covers holds 0, a transparent pixel.
func composeStill(area rect, layers []stillLayer) stillImage {
	width, height := int(area.right-area.left), int(area.bottom-area.top)
	still := stillImage{width: width, height: height, pixels: make([]byte, width*height*4)}
	for index := len(layers) - 1; index >= 0; index-- {
		layer := layers[index]
		for row := 0; row < layer.image.height; row++ {
			y := layer.y + row - int(area.top)
			if y < 0 || y >= height {
				continue
			}
			for column := 0; column < layer.image.width; column++ {
				x := layer.x + column - int(area.left)
				if x < 0 || x >= width {
					continue
				}
				source := layer.image.pixels[(row*layer.image.width+column)*4:][:4]
				target := still.pixels[(y*width+x)*4:][:4]
				over(target, source)
			}
		}
	}
	return still
}

// over draws the premultiplied pixel source over the premultiplied pixel target.
func over(target, source []byte) {
	cover := 255 - uint32(source[3])
	for channel := range 4 {
		target[channel] = byte(uint32(source[channel]) + (uint32(target[channel])*cover+127)/255)
	}
}

// straightPixels is the picture as RGBA rows with straight alpha, the samples of a PNG: each colour is divided by its alpha, and a
// pixel of alpha 0 is 0.
func straightPixels(still stillImage) *image.NRGBA {
	picture := image.NewNRGBA(image.Rect(0, 0, still.width, still.height))
	for index := 0; index < still.width*still.height; index++ {
		blue, green, red, alpha := still.pixels[index*4], still.pixels[index*4+1], still.pixels[index*4+2], still.pixels[index*4+3]
		target := picture.Pix[index*4:][:4]
		if alpha == 0 {
			continue
		}
		target[0], target[1], target[2], target[3] = straight(red, alpha), straight(green, alpha), straight(blue, alpha), alpha
	}
	return picture
}

// straight divides a premultiplied colour by its alpha, rounded, at most 255.
func straight(colour, alpha byte) byte {
	return byte(min(255, (uint32(colour)*255+uint32(alpha)/2)/uint32(alpha)))
}

// profileName is the file name of an ICC profile in a recording folder, color-<first 16 hexadecimal digits of its SHA-256>.icc
// (docs/spec/diagnostics.md).
func profileName(profile []byte) string {
	digest := sha256.Sum256(profile)
	return "color-" + hex.EncodeToString(digest[:])[:16] + ".icc"
}

// pngSignature is the first eight bytes of every PNG.
var pngSignature = []byte("\x89PNG\r\n\x1a\n")

// stillPNG encodes the picture as a PNG with 8 bits per sample, RGB when every pixel is opaque and RGBA otherwise, that names its
// colour space by the ICC profile profile in an iCCP chunk after its header. image/png writes no iCCP chunk, so the chunk is added
// to its output: an iCCP chunk comes before the image data, and the header chunk of image/png is the first chunk, 25 bytes long.
func stillPNG(still stillImage, profile []byte) ([]byte, error) {
	if len(profile) == 0 {
		return nil, fmt.Errorf("the PNG of the still has no colour profile")
	}
	var encoded bytes.Buffer
	if err := png.Encode(&encoded, straightPixels(still)); err != nil {
		return nil, fmt.Errorf("the PNG of the still was not encoded: %w", err)
	}
	data := encoded.Bytes()
	const header = 8 + 25
	if len(data) < header || !bytes.HasPrefix(data, pngSignature) || string(data[12:16]) != "IHDR" {
		return nil, fmt.Errorf("image/png wrote %d bytes that do not begin with a PNG header", len(data))
	}
	// The chunk holds the name of the profile, a 0 byte, the compression method 0 (zlib) and the compressed profile.
	var body bytes.Buffer
	body.WriteString("_\x00\x00")
	compressor := zlib.NewWriter(&body)
	if _, err := compressor.Write(profile); err != nil {
		return nil, fmt.Errorf("the colour profile of the PNG was not compressed: %w", err)
	}
	if err := compressor.Close(); err != nil {
		return nil, fmt.Errorf("the colour profile of the PNG was not compressed: %w", err)
	}
	chunk := pngChunk("iCCP", body.Bytes())
	return append(append(append([]byte{}, data[:header]...), chunk...), data[header:]...), nil
}

// pngChunk is a PNG chunk of kind with body: its length, its kind, its body and the CRC-32 of its kind and body.
func pngChunk(kind string, body []byte) []byte {
	chunk := binary.BigEndian.AppendUint32(nil, uint32(len(body)))
	chunk = append(append(chunk, kind...), body...)
	return binary.BigEndian.AppendUint32(chunk, crc32.ChecksumIEEE(chunk[4:]))
}
