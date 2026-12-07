//go:build linux

package linux

// The clipboard of the Go module against the answers of the native library. The library reads the X selection on the main
// thread, which a Go test does not run, so the test replaces the bound functions with functions that answer as the library
// answers (packages/native/tests/platform/linux/clipboard_test.c checks the library itself), in texts that the library allocates,
// which the module frees.

import (
	"bytes"
	"slices"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// replaceClipboard replaces the bound clipboard functions for the test: the clipboard answers reply to each read and write.
func replaceClipboard(t *testing.T, reply *string) (opened, closed *int) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	savedOpen, savedClose := mainSpClipboardOpen, mainSpClipboardClose
	savedText, savedWrite := mainSpClipboardReadText, mainSpClipboardWriteText
	savedPng, savedURLs := mainSpClipboardReadPng, mainSpClipboardReadFileUrls
	t.Cleanup(func() {
		mainSpClipboardOpen, mainSpClipboardClose = savedOpen, savedClose
		mainSpClipboardReadText, mainSpClipboardWriteText = savedText, savedWrite
		mainSpClipboardReadPng, mainSpClipboardReadFileUrls = savedPng, savedURLs
	})
	board := new(byte)
	opened, closed = new(int), new(int)
	mainSpClipboardOpen = func(name *byte) unsafe.Pointer {
		if name != nil {
			t.Error("the module opened a named clipboard, not the clipboard of the person")
		}
		*opened++
		return unsafe.Pointer(board)
	}
	mainSpClipboardClose = func(clipboard unsafe.Pointer) {
		if clipboard != unsafe.Pointer(board) {
			t.Error("the module closed another clipboard")
		}
		*closed++
	}
	answer := func(unsafe.Pointer) *byte { return strdup(*reply) }
	mainSpClipboardReadText, mainSpClipboardReadPng, mainSpClipboardReadFileUrls = answer, answer, answer
	mainSpClipboardWriteText = func(clipboard unsafe.Pointer, _ string) *byte { return answer(clipboard) }
	return opened, closed
}

// contract: platform.linux.clipboard-goes-through-the-library
func TestClipboardReadAnswersTheValueOfTheLibrary(t *testing.T) {
	var reply string
	opened, closed := replaceClipboard(t, &reply)
	for _, c := range []struct {
		kind, reply string
		want        platform.ClipboardValue
		err         string
	}{
		{"text", `{"status":"ok","type":"text","text":"클립보드"}`, platform.ClipboardValue{Present: true, Type: "text", Text: "클립보드"}, ""},
		{"text", `{"status":"absent","type":"text"}`, platform.ClipboardValue{}, ""},
		{"png", `{"status":"ok","type":"png","base64":"/wBh"}`, platform.ClipboardValue{Present: true, Type: "png", PNG: []byte{0xff, 0, 'a'}}, ""},
		{"fileURLs", `{"status":"ok","type":"fileURLs","urls":["file:///tmp/a"]}`,
			platform.ClipboardValue{Present: true, Type: "fileURLs", URLs: []string{"file:///tmp/a"}}, ""},
		{"text", `{"status":"error","error":"the owner of the clipboard gave no text"}`, platform.ClipboardValue{},
			"the owner of the clipboard gave no text"},
	} {
		reply = c.reply
		value, err := (implementation{}).ClipboardRead(c.kind)
		if c.err != "" {
			if err == nil || err.Error() != c.err {
				t.Errorf("ClipboardRead(%s) of %s answered %v, want the error %q", c.kind, c.reply, err, c.err)
			}
			continue
		}
		if err != nil || value.Present != c.want.Present || value.Type != c.want.Type || value.Text != c.want.Text ||
			!bytes.Equal(value.PNG, c.want.PNG) || !slices.Equal(value.URLs, c.want.URLs) {
			t.Errorf("ClipboardRead(%s) of %s answered %+v, %v; want %+v", c.kind, c.reply, value, err, c.want)
		}
	}
	if _, err := (implementation{}).ClipboardRead("rtf"); err == nil || err.Error() != "unsupported clipboard type rtf" {
		t.Errorf("ClipboardRead(rtf) answered %v, want the unsupported type", err)
	}
	if *opened != 5 || *closed != 5 {
		t.Errorf("the module opened the clipboard %d times and closed it %d times, want 5 and 5", *opened, *closed)
	}
}

// contract: platform.linux.clipboard-goes-through-the-library
func TestClipboardWriteTextReturnsTheErrorOfTheLibrary(t *testing.T) {
	var reply string
	replaceClipboard(t, &reply)
	reply = `{"status":"ok"}`
	if err := (implementation{}).ClipboardWriteText("text"); err != nil {
		t.Errorf("an accepted write answered %v", err)
	}
	reply = `{"status":"error","error":"text is not valid UTF-8"}`
	if err := (implementation{}).ClipboardWriteText("text"); err == nil || err.Error() != "text is not valid UTF-8" {
		t.Errorf("a refused write answered %v", err)
	}
	if err := (implementation{}).ClipboardWriteText("a\x00b"); err == nil || err.Error() != "clipboard text holds a NUL character" {
		t.Errorf("a text with a NUL character answered %v", err)
	}
}
