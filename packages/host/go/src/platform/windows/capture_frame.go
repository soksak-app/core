//go:build windows && diagnostics

package windows

// The images and the records of the stills of Windows without a call of the system: the composition of the windows of a still into
// one image, the PNG of a still with the ICC profile of its display (capture.go), and the plan, the frame files, stills.jsonl and
// the counts of a recording (capture_recording.go).

import (
	"bytes"
	"compress/zlib"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"hash/crc32"
	"image"
	"image/png"
	"math"
	"strconv"

	"github.com/pierrec/lz4/v4"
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

// The frame file of a still of a recording (docs/spec/endpoint.md), as the native library of macOS and Linux writes it: three
// little-endian uint32 (width, height, row stride), eight float64 (content x, y, width and height, content scale, device scale, and
// the request time and the completion time of the still in ms on the capture clock), the marker LZ4S, the uint32 byte count of the
// compressed block and the uint32 CRC-32 (IEEE, as zlib crc32) of the pixels, then one raw LZ4 block of all pixels with their row
// padding: the block that LZ4_compress_default writes in capture.c, which CompressBlock of pierrec/lz4 writes here.
const (
	frameHeaderBytes        = 3*4 + 8*8
	frameEncodedHeaderBytes = frameHeaderBytes + 12
	frameMarker             = "LZ4S"
)

// The outcomes of a still of a recording.
const (
	outcomeNotRequested = "not-requested"
	outcomeWritten      = "written"
	outcomeFailed       = "failed"
)

// stillPlan is the number of stills that a recording plans, or the reason that the plan is refused, with the messages of the
// native library: gap from 1 to 1000 ms and one of seconds (above 0, at most 600) and frames (1 to 4096), at most 4096 stills.
func stillPlan(gap, seconds float64, frames int) (int, error) {
	if math.IsNaN(gap) || math.IsInf(gap, 0) || gap < 1 || gap > 1000 {
		return 0, errors.New("gap must be a number of milliseconds from 1 to 1000")
	}
	hasSeconds, hasFrames := seconds != 0, frames != 0
	switch {
	case hasSeconds && hasFrames:
		return 0, errors.New("give seconds or frames, not both")
	case !hasSeconds && !hasFrames:
		return 0, errors.New("a recording needs seconds or frames")
	case hasSeconds:
		if !(seconds > 0 && seconds <= 600) {
			return 0, errors.New("seconds must be above 0 and at most 600")
		}
		// Every still whose planned time n·gap is before the length.
		count := math.Ceil(seconds * 1000 / gap)
		if count > 4096 {
			return 0, fmt.Errorf("the recording plans %.0f stills, more than 4096", count)
		}
		return int(count), nil
	}
	if frames < 1 || frames > 4096 {
		return 0, errors.New("frames must be an integer from 1 to 4096")
	}
	return frames, nil
}

// plannedTime is the time (ns) at which still index of a recording that started at start is planned.
func plannedTime(start uint64, gap float64, index int) uint64 {
	return start + uint64(math.Round(float64(index)*gap*1e6))
}

// encodeFrame is the frame file of still: its header with the scale of its window and the request and completion times (ns), and
// the LZ4 block of its pixels.
func encodeFrame(still stillImage, scale float64, requested, completed uint64) ([]byte, error) {
	pixels := still.pixels
	encoded := make([]byte, frameEncodedHeaderBytes+lz4.CompressBlockBound(len(pixels)))
	binary.LittleEndian.PutUint32(encoded[0:], uint32(still.width))
	binary.LittleEndian.PutUint32(encoded[4:], uint32(still.height))
	binary.LittleEndian.PutUint32(encoded[8:], uint32(still.width*4))
	for index, value := range []float64{0, 0, float64(still.width) / scale, float64(still.height) / scale, 1, scale,
		float64(requested) / 1e6, float64(completed) / 1e6} {
		binary.LittleEndian.PutUint64(encoded[12+index*8:], math.Float64bits(value))
	}
	copy(encoded[frameHeaderBytes:], frameMarker)
	count, err := lz4.CompressBlock(pixels, encoded[frameEncodedHeaderBytes:], nil)
	if err != nil {
		return nil, fmt.Errorf("the frame could not be losslessly compressed: %w", err)
	}
	if count <= 0 {
		return nil, fmt.Errorf("the frame could not be losslessly compressed (capacity %d)", len(encoded)-frameEncodedHeaderBytes)
	}
	binary.LittleEndian.PutUint32(encoded[frameHeaderBytes+4:], uint32(count))
	binary.LittleEndian.PutUint32(encoded[frameHeaderBytes+8:], crc32.ChecksumIEEE(pixels))
	return encoded[:frameEncodedHeaderBytes+count], nil
}

// stillRow is the record of one planned still, a row of stills.jsonl. A time of 0 is a time that was not read; windows is nil for a
// still that was not requested.
type stillRow struct {
	outcome              string
	requested, completed uint64
	failure              *string
	frame                bool
	profile              string
	windows              []uintptr
	stages               [5]uint64
}

// stageNames are the processing ticks of a row, in the order of stillRow.stages.
var stageNames = [5]string{"writeStartTime", "writeCompleteTime", "writerEnqueuedTime", "writerStartTime", "writerCompleteTime"}

// The stages of the processing of a still, as indices of stillRow.stages.
const (
	stageWriteStart = iota
	stageWriteComplete
	stageWriterEnqueued
	stageWriterStart
	stageWriterComplete
)

// tickText is a time of the capture clock as the decimal string of its nanoseconds, or nil (null) for a time that was not read.
func tickText(time uint64) any {
	if time == 0 {
		return nil
	}
	return strconv.FormatUint(time, 10)
}

// stillsJSONL is stills.jsonl of a recording: one row per planned still, with the times in nanoseconds of the capture clock in the
// fields of the mach ticks of macOS and the timebase 1/1, as the recordings of Linux write them. The capture names no colour space,
// so colorSpace is null and the profile file names the space.
func stillsJSONL(rows []stillRow, start uint64, gap float64) ([]byte, error) {
	type field struct {
		name  string
		value any
	}
	var lines bytes.Buffer
	for index, row := range rows {
		var failure, frame, windows, profile any
		if row.failure != nil {
			failure = *row.failure
		}
		if row.frame {
			frame = fmt.Sprintf("frame-%04d.bgra", index)
			profile = row.profile
		}
		if row.windows != nil {
			numbers := make([]uint64, len(row.windows))
			for at, window := range row.windows {
				numbers[at] = uint64(window)
			}
			windows = numbers
		}
		fields := []field{{"index", index}, {"planned", tickText(plannedTime(start, gap, index))},
			{"requested", tickText(row.requested)}, {"completed", tickText(row.completed)}, {"outcome", row.outcome},
			{"error", failure}, {"frame", frame}, {"windows", windows}, {"colorSpace", nil}, {"colorProfile", profile},
			{"requestedGap", gap}, {"machTimebaseNumerator", 1}, {"machTimebaseDenominator", 1}}
		for at, name := range stageNames {
			fields = append(fields, field{name, tickText(row.stages[at])})
		}
		lines.WriteByte('{')
		for at, each := range fields {
			value, err := json.Marshal(each.value)
			if err != nil {
				return nil, fmt.Errorf("stills.jsonl row %d: %w", index, err)
			}
			if at > 0 {
				lines.WriteByte(',')
			}
			fmt.Fprintf(&lines, "%q:%s", each.name, value)
		}
		lines.WriteString("}\n")
	}
	return lines.Bytes(), nil
}

// recordingCounts are the counts of a stopped recording: the planned stills without a written frame, the stills requested more
// than one gap after their planned time, and the longest interval (ms) between the request times of two consecutive written frames.
func recordingCounts(rows []stillRow, start uint64, gap float64) (missed, late int, longest float64) {
	var previous uint64
	step := uint64(math.Round(gap * 1e6))
	for index, row := range rows {
		if row.outcome != outcomeWritten {
			missed++
		} else {
			if previous != 0 && row.requested > previous {
				longest = max(longest, float64(row.requested-previous)/1e6)
			}
			previous = row.requested
		}
		if row.requested > plannedTime(start, gap, index)+step {
			late++
		}
	}
	return missed, late, longest
}

// noDisplayLink is the reason of display-link.json: Windows gives no callback of each refresh of a display, which the trace of
// macOS records from CADisplayLink, so a recording on Windows observes no display link.
const noDisplayLink = "Windows gives no callback of each refresh of the display, so a recording on Windows observes no display link"

// displayLinkJSON is display-link.json of a recording on Windows: the state unavailable with its reason and no observation.
func displayLinkJSON() []byte {
	return []byte(fmt.Sprintf("{\n  \"state\": \"unavailable\",\n  \"reason\": %q,\n  \"observations\": [],\n  \"omittedObservations\": 0\n}\n",
		noDisplayLink))
}
