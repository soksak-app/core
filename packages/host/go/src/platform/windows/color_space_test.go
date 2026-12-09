//go:build windows

package windows

import (
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"reflect"
	"testing"
	"unicode/utf16"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// profileWithDescription is an ICC profile of a header and one desc tag holding data.
func profileWithDescription(data []byte) []byte {
	profile := make([]byte, 128)
	profile = binary.BigEndian.AppendUint32(profile, 1)
	profile = append(profile, "desc"...)
	profile = binary.BigEndian.AppendUint32(profile, 128+4+12)
	profile = binary.BigEndian.AppendUint32(profile, uint32(len(data)))
	return append(profile, data...)
}

// textDescription is the data of a textDescriptionType that holds text.
func textDescription(text string) []byte {
	data := []byte("desc\x00\x00\x00\x00")
	data = binary.BigEndian.AppendUint32(data, uint32(len(text)+1))
	data = append(data, text...)
	return append(data, 0)
}

// localizedDescription is the data of a multiLocalizedUnicodeType whose records hold texts, in their order.
func localizedDescription(texts ...string) []byte {
	data := []byte("mluc\x00\x00\x00\x00")
	data = binary.BigEndian.AppendUint32(data, uint32(len(texts)))
	data = binary.BigEndian.AppendUint32(data, 12)
	offset := 16 + 12*len(texts)
	var strings []byte
	for _, text := range texts {
		var units []byte
		for _, unit := range utf16.Encode([]rune(text)) {
			units = binary.BigEndian.AppendUint16(units, unit)
		}
		data = append(data, "enUS"...)
		data = binary.BigEndian.AppendUint32(data, uint32(len(units)))
		data = binary.BigEndian.AppendUint32(data, uint32(offset))
		offset += len(units)
		strings = append(strings, units...)
	}
	return append(data, strings...)
}

// contract: platform.windows.window.color-space-is-the-display-profile
func TestATextDescriptionNamesTheProfile(t *testing.T) {
	if name, err := profileDescription(profileWithDescription(textDescription("sRGB IEC61966-2.1"))); err != nil || name != "sRGB IEC61966-2.1" {
		t.Fatalf("the description is %q, %v", name, err)
	}
}

// contract: platform.windows.window.color-space-is-the-display-profile
func TestTheFirstRecordOfAMultiLocalizedDescriptionNamesTheProfile(t *testing.T) {
	name, err := profileDescription(profileWithDescription(localizedDescription("Display P3 – Monitor", "Autre")))
	if err != nil || name != "Display P3 – Monitor" {
		t.Fatalf("the description is %q, %v", name, err)
	}
}

// contract: platform.windows.window.color-space-is-the-display-profile
func TestAProfileWithoutAReadableDescriptionIsRefused(t *testing.T) {
	without := binary.BigEndian.AppendUint32(make([]byte, 128), 0)
	truncated := profileWithDescription(textDescription("cut"))
	truncated = truncated[:len(truncated)-3]
	for name, profile := range map[string][]byte{
		"a short profile":               make([]byte, 64),
		"a profile without tags":        without,
		"a cut description":             truncated,
		"a description of another type": profileWithDescription([]byte("text\x00\x00\x00\x00abc")),
		"an empty description":          profileWithDescription(textDescription("")),
	} {
		if description, err := profileDescription(profile); err == nil {
			t.Fatalf("%s gave the description %q", name, description)
		}
	}
}

// contract: platform.windows.window.color-space-is-the-display-profile
func TestTheColorSpaceOfAWindowIsTheProfileOfItsDisplay(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	profile, err := displayProfile(window)
	if err != nil {
		t.Fatalf("the display has no profile: %v", err)
	}
	text, err := implementation{}.WindowColorSpace(platform.Window(window))
	if err != nil {
		t.Fatalf("the color space was not read: %v", err)
	}
	var space map[string]any
	if err := json.Unmarshal([]byte(text), &space); err != nil {
		t.Fatal(err)
	}
	name, err := profileDescription(profile)
	if err != nil {
		t.Fatal(err)
	}
	digest := sha256.Sum256(profile)
	want := map[string]any{"name": name, "iccSHA256": hex.EncodeToString(digest[:])}
	if !reflect.DeepEqual(space, want) {
		t.Fatalf("the color space is %v, want %v", space, want)
	}
}
