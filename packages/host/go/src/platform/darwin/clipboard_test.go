//go:build darwin

package darwin

// The clipboard of the Go module against the answers of the native library. The library reads and writes the clipboard of the
// person, which a test does not change, so the test replaces the bound functions with ones that answer as the library answers, in
// texts that the library allocates, which the module frees.

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A read answers the value of the requested kind, or no value when the clipboard holds none of that kind, and the refusal of the
// library; a write answers the result of the library, and a text with a NUL character is refused before the library.
// contract: platform.darwin.clipboard-goes-through-the-library
func TestTheClipboardAnswersTheValuesOfTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	board := new(byte)
	answer := ""
	var written []string
	opened, closed := 0, 0
	native.MainSpClipboardOpen = func(name *byte) unsafe.Pointer {
		if name != nil {
			t.Errorf("the module opened the clipboard %q, want the clipboard of the person", native.GoString(name))
		}
		opened++
		return unsafe.Pointer(board)
	}
	native.MainSpClipboardClose = func(unsafe.Pointer) { closed++ }
	answered := func(unsafe.Pointer) *byte { return native.CString(answer) }
	native.MainSpClipboardReadText = answered
	native.MainSpClipboardReadPng = answered
	native.MainSpClipboardReadFileUrls = answered
	native.MainSpClipboardWriteText = func(_ unsafe.Pointer, text *byte) *byte {
		written = append(written, native.GoString(text))
		return native.CString(answer)
	}
	host := implementation{}
	reads := []struct {
		kind, answer string
		want         platform.ClipboardValue
	}{
		{"text", `{"status":"ok","text":"copied"}`, platform.ClipboardValue{Present: true, Type: "text", Text: "copied"}},
		{"png", `{"status":"ok","base64":"iVBORw=="}`, platform.ClipboardValue{Present: true, Type: "png", PNG: []byte{0x89, 'P', 'N', 'G'}}},
		{"fileURLs", `{"status":"ok","urls":["file:///a","file:///b"]}`, platform.ClipboardValue{Present: true, Type: "fileURLs", URLs: []string{"file:///a", "file:///b"}}},
		{"png", `{"status":"absent"}`, platform.ClipboardValue{}},
	}
	for _, read := range reads {
		answer = read.answer
		if got, err := host.ClipboardRead(read.kind); err != nil || !reflect.DeepEqual(got, read.want) {
			t.Errorf("a %s read of %s answered %+v and %v, want %+v", read.kind, read.answer, got, err, read.want)
		}
	}
	answer = `{"status":"error","error":"the pasteboard refused"}`
	if _, err := host.ClipboardRead("text"); err == nil || err.Error() != "the pasteboard refused" {
		t.Errorf("a refused read answered %v", err)
	}
	if err := host.ClipboardWriteText("written"); err == nil || err.Error() != "the pasteboard refused" {
		t.Errorf("a refused write answered %v", err)
	}
	answer = `{"status":"ok"}`
	if err := host.ClipboardWriteText("written"); err != nil {
		t.Errorf("an accepted write answered %v", err)
	}
	if err := host.ClipboardWriteText("a\x00b"); err == nil || err.Error() != "clipboard text holds a NUL character" {
		t.Errorf("a text with a NUL character answered %v", err)
	}
	if !reflect.DeepEqual(written, []string{"written", "written"}) {
		t.Errorf("the library received the texts %q, want the two texts without NUL", written)
	}
	if opened != 7 || closed != 7 {
		t.Errorf("the module opened the clipboard %d times and closed it %d times, want 7 and 7", opened, closed)
	}
}
