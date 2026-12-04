//go:build windows && diagnostics

package windows

import (
	"bytes"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"hash/crc32"
	"image"
	"image/png"
	"math"
	"regexp"
	"strings"
	"testing"

	"github.com/pierrec/lz4/v4"
)

// decodedFrame is a frame file as the reader of recordings reads it (packages/window-check): its size, its row stride, its eight
// header values and its pixels.
type decodedFrame struct {
	width, height, stride int
	values                [8]float64
	pixels                []byte
}

// readFrame reads a frame file as the reader of recordings does: an 88-byte header with the marker LZ4S at byte 76, exactly the
// declared count of compressed bytes after it, one LZ4 block that restores stride × height bytes, and the CRC-32 of those bytes.
func readFrame(data []byte) (decodedFrame, error) {
	if len(data) < frameEncodedHeaderBytes {
		return decodedFrame{}, fmt.Errorf("the frame has %d bytes, fewer than its header", len(data))
	}
	if string(data[76:80]) != "LZ4S" {
		return decodedFrame{}, fmt.Errorf("the frame has the marker %q", data[76:80])
	}
	frame := decodedFrame{width: int(binary.LittleEndian.Uint32(data)), height: int(binary.LittleEndian.Uint32(data[4:])),
		stride: int(binary.LittleEndian.Uint32(data[8:]))}
	for index := range frame.values {
		frame.values[index] = math.Float64frombits(binary.LittleEndian.Uint64(data[12+index*8:]))
	}
	count, checksum := int(binary.LittleEndian.Uint32(data[80:])), binary.LittleEndian.Uint32(data[84:])
	if len(data) != frameEncodedHeaderBytes+count {
		return decodedFrame{}, fmt.Errorf("the frame has %d bytes after its header, not the declared %d", len(data)-88, count)
	}
	frame.pixels = make([]byte, frame.stride*frame.height)
	restored, err := lz4.UncompressBlock(data[88:], frame.pixels)
	if err != nil || restored != len(frame.pixels) {
		return decodedFrame{}, fmt.Errorf("the block restored %d of %d bytes: %v", restored, len(frame.pixels), err)
	}
	if crc32.ChecksumIEEE(frame.pixels) != checksum {
		return decodedFrame{}, fmt.Errorf("the pixels do not match the checksum %#x", checksum)
	}
	return frame, nil
}

// The plan of a recording takes the gap and one length with the messages of the native start.
// contract: platform.windows.capture.recording-plans-its-stills
func TestTheRecordingPlanTakesTheGapAndOneLength(t *testing.T) {
	for _, test := range []struct {
		gap, seconds float64
		frames, want int
		failure      string
	}{
		{gap: 20, frames: 5, want: 5},
		{gap: 10, seconds: 1, want: 100},
		{gap: 3, seconds: 0.01, want: 4},
		{gap: 0.5, frames: 5, failure: "gap must be a number of milliseconds from 1 to 1000"},
		{gap: math.NaN(), frames: 5, failure: "gap must be a number of milliseconds from 1 to 1000"},
		{gap: 10, seconds: 1, frames: 5, failure: "give seconds or frames, not both"},
		{gap: 10, failure: "a recording needs seconds or frames"},
		{gap: 10, seconds: 601, failure: "seconds must be above 0 and at most 600"},
		{gap: 10, frames: 4097, failure: "frames must be an integer from 1 to 4096"},
		{gap: 1, seconds: 5, failure: "the recording plans 5000 stills, more than 4096"},
	} {
		planned, err := stillPlan(test.gap, test.seconds, test.frames)
		if test.failure != "" {
			if err == nil || err.Error() != test.failure {
				t.Errorf("plan %+v: error %v, want %q", test, err, test.failure)
			}
			continue
		}
		if err != nil || planned != test.want {
			t.Errorf("plan %+v: %d stills, %v, want %d", test, planned, err, test.want)
		}
	}
}

// A frame file holds the header of the native frames and an LZ4 block that the reader of recordings restores to the pixels.
// contract: platform.windows.capture.recording-frame-is-the-native-format
func TestAFrameFileIsReadAsTheNativeFrames(t *testing.T) {
	still := filledImage(3, 2, [4]byte{1, 2, 3, 255})
	copy(still.pixels[4:], []byte{9, 8, 7, 128})
	data, err := encodeFrame(still, 1.5, 2_000_000, 3_500_000)
	if err != nil {
		t.Fatal(err)
	}
	frame, err := readFrame(data)
	if err != nil {
		t.Fatal(err)
	}
	if frame.width != 3 || frame.height != 2 || frame.stride != 12 {
		t.Fatalf("frame %d × %d, stride %d, want 3 × 2, stride 12", frame.width, frame.height, frame.stride)
	}
	if want := [8]float64{0, 0, 2, 4.0 / 3, 1, 1.5, 2, 3.5}; frame.values != want {
		t.Fatalf("header values %v, want %v", frame.values, want)
	}
	if !bytes.Equal(frame.pixels, still.pixels) {
		t.Fatalf("pixels %v, want %v", frame.pixels, still.pixels)
	}
	broken := append([]byte{}, data...)
	broken[84]++
	if _, err := readFrame(broken); err == nil {
		t.Fatal("a frame with a wrong checksum was read")
	}
}

// stills.jsonl has one row per planned still with the times as decimal strings of nanoseconds, and the counts follow the rows.
// contract: platform.windows.capture.recording-records-its-stills
func TestTheStillRowsAndTheCountsOfARecording(t *testing.T) {
	failure := "window 7 is not on screen"
	rows := []stillRow{
		{outcome: outcomeWritten, requested: 1_000_000, completed: 1_500_000, frame: true, profile: "color-0123456789abcdef.icc",
			windows: []uintptr{7, 9}, stages: [5]uint64{1_600_000, 1_700_000, 1_800_000, 1_900_000, 2_000_000}},
		{outcome: outcomeFailed, requested: 32_000_000, failure: &failure, windows: []uintptr{}},
		{outcome: outcomeWritten, requested: 41_000_000, completed: 41_200_000, frame: true, profile: "color-0123456789abcdef.icc",
			windows: []uintptr{7}},
		{outcome: outcomeNotRequested},
	}
	data, err := stillsJSONL(rows, 1_000_000, 10)
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
	if len(lines) != 4 {
		t.Fatalf("%d rows, want 4", len(lines))
	}
	var first, second, last map[string]any
	for at, target := range []*map[string]any{&first, &second, &last} {
		if err := json.Unmarshal([]byte(lines[[]int{0, 1, 3}[at]]), target); err != nil {
			t.Fatal(err)
		}
	}
	for name, want := range map[string]any{"index": 0.0, "planned": "1000000", "requested": "1000000", "completed": "1500000",
		"outcome": "written", "error": nil, "frame": "frame-0000.bgra", "colorSpace": nil, "colorProfile": "color-0123456789abcdef.icc",
		"requestedGap": 10.0, "machTimebaseNumerator": 1.0, "machTimebaseDenominator": 1.0, "writerCompleteTime": "2000000"} {
		if fmt.Sprint(first[name]) != fmt.Sprint(want) {
			t.Errorf("row 0 %s is %v, want %v", name, first[name], want)
		}
	}
	if fmt.Sprint(first["windows"]) != "[7 9]" || second["error"] != failure || second["frame"] != nil || second["completed"] != nil {
		t.Errorf("rows 0 and 1: %v, %v", first, second)
	}
	if last["requested"] != nil || last["windows"] != nil || last["outcome"] != "not-requested" || last["planned"] != "31000000" {
		t.Errorf("row 3: %v", last)
	}
	// Still 1 is requested 21 ms after its plan of 11 ms, more than one gap of 10 ms; stills 1 and 3 have no frame.
	missed, late, longest := recordingCounts(rows, 1_000_000, 10)
	if missed != 2 || late != 2 || longest != 40 {
		t.Fatalf("missed %d, late %d, longest %v, want 2, 2, 40", missed, late, longest)
	}
}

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
