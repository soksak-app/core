//go:build windows

package windows

// The clipboard of the Windows module (clipboard.go). The clipboard is the clipboard of the person, which a test does not change, so
// the test judges the conversions of the bytes of each format and the refusals before the system.

import (
	"encoding/binary"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"unicode/utf16"
)

// dropFiles is a DROPFILES of wide characters that lists paths.
func dropFiles(wide bool, paths ...string) []byte {
	data := make([]byte, dropFilesHeader)
	binary.LittleEndian.PutUint32(data[0:4], dropFilesHeader)
	if wide {
		binary.LittleEndian.PutUint32(data[16:20], 1)
	}
	for _, path := range append(paths, "") {
		for _, unit := range append(utf16.Encode([]rune(path)), 0) {
			data = binary.LittleEndian.AppendUint16(data, unit)
		}
	}
	return data
}

// A read of text is CF_UNICODETEXT up to its first NUL, of png the registered PNG up to 16 MiB and of fileURLs the paths of
// CF_HDROP as file URLs; a file list without wide characters and a larger PNG are refused, and a write of text puts CF_UNICODETEXT
// and refuses a text with a NUL character before the system.
// contract: platform.windows.clipboard-reads-the-formats-of-the-system
func TestClipboardConvertsTheFormatsOfTheSystem(t *testing.T) {
	if got := clipboardText(append(utf16.Encode([]rune("copied ✓ 😀")), 0, 'x')); got != "copied ✓ 😀" {
		t.Errorf("text = %q", got)
	}
	if got := clipboardText(utf16.Encode([]rune("no end"))); got != "no end" {
		t.Errorf("text without its NUL = %q", got)
	}
	units, err := clipboardTextUnits("written")
	if err != nil || !reflect.DeepEqual(units, append(utf16.Encode([]rune("written")), 0)) {
		t.Errorf("units = %v, %v", units, err)
	}
	if _, err := clipboardTextUnits("a\x00b"); err == nil || err.Error() != "clipboard text holds a NUL character" {
		t.Errorf("a text with a NUL: %v", err)
	}
	if err := (implementation{}).ClipboardWriteText("a\x00b"); err == nil || err.Error() != "clipboard text holds a NUL character" {
		t.Errorf("a write with a NUL: %v", err)
	}
	png := []byte{0x89, 'P', 'N', 'G'}
	if got, err := clipboardPNG(png); err != nil || !reflect.DeepEqual(got, png) {
		t.Errorf("png = %v, %v", got, err)
	}
	if _, err := clipboardPNG(make([]byte, clipboardPNGLimit+1)); err == nil || err.Error() != "clipboard PNG exceeds 16 MiB" {
		t.Errorf("a larger PNG: %v", err)
	}
	folder := t.TempDir()
	file := filepath.Join(folder, "a b é#.txt")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	urls, err := dropFileURLs(dropFiles(true, file, folder))
	fileWant, _ := fileURL(file)
	folderWant, _ := fileURL(folder)
	want := []string{fileWant, folderWant}
	if !strings.HasSuffix(fileWant, "/a%20b%20%C3%A9%23.txt") || !strings.HasSuffix(folderWant, "/") {
		t.Errorf("the file URLs of a drop are %s and %s", fileWant, folderWant)
	}
	if err != nil || !reflect.DeepEqual(urls, want) {
		t.Errorf("file URLs = %v, %v", urls, err)
	}
	if urls, err := dropFileURLs(dropFiles(true)); err != nil || len(urls) != 0 {
		t.Errorf("an empty file list = %v, %v", urls, err)
	}
	if _, err := dropFileURLs(dropFiles(true, filepath.Join(folder, "missing"))); err == nil {
		t.Error("a missing path was read")
	}
	if _, err := dropFileURLs(dropFiles(false, `C:\a`)); err == nil || err.Error() != "the file list of the clipboard does not hold wide characters" {
		t.Errorf("a list without wide characters: %v", err)
	}
	unended := dropFiles(true, `C:\a`)
	if _, err := dropFileURLs(unended[:len(unended)-4]); err == nil || err.Error() != "the file list of the clipboard has no end" {
		t.Errorf("a list without its end: %v", err)
	}
	if _, err := dropFileURLs(make([]byte, 8)); err == nil || !strings.Contains(err.Error(), "shorter than its header") {
		t.Errorf("a short list: %v", err)
	}
	if _, err := (implementation{}).ClipboardRead("rtf"); err == nil || err.Error() != "unsupported clipboard type rtf" {
		t.Errorf("an unknown kind: %v", err)
	}
}
