//go:build linux

package linux

// The clipboard of the native library (host_api_clipboard.h): the X selection CLIPBOARD through GtkClipboard. Each call runs on
// the main thread, and each answer is a JSON text of the library.

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	mainSpClipboardOpen         func(name *byte) unsafe.Pointer
	mainSpClipboardClose        func(clipboard unsafe.Pointer)
	mainSpClipboardReadText     func(clipboard unsafe.Pointer) *byte
	mainSpClipboardWriteText    func(clipboard unsafe.Pointer, text string) *byte
	mainSpClipboardReadPng      func(clipboard unsafe.Pointer) *byte
	mainSpClipboardReadFileUrls func(clipboard unsafe.Pointer) *byte
)

func init() {
	bind("main_sp_clipboard_open", &mainSpClipboardOpen)
	bind("main_sp_clipboard_close", &mainSpClipboardClose)
	bind("main_sp_clipboard_read_text", &mainSpClipboardReadText)
	bind("main_sp_clipboard_write_text", &mainSpClipboardWriteText)
	bind("main_sp_clipboard_read_png", &mainSpClipboardReadPng)
	bind("main_sp_clipboard_read_file_urls", &mainSpClipboardReadFileUrls)
}

func clipboardJSON(value *byte) (map[string]any, error) {
	if value == nil {
		return nil, fmt.Errorf("clipboard native call returned null")
	}
	text := ownedText(value)
	var result map[string]any
	if err := json.Unmarshal([]byte(text), &result); err != nil {
		return nil, fmt.Errorf("invalid clipboard response: %w", err)
	}
	return result, nil
}

func clipboardStatus(result map[string]any) error {
	if result["status"] == "error" {
		reason, ok := result["error"].(string)
		if !ok {
			return fmt.Errorf("clipboard error without its text: %v", result)
		}
		return fmt.Errorf("%s", reason)
	}
	if result["status"] != "ok" {
		return fmt.Errorf("clipboard operation was not accepted: %v", result)
	}
	return nil
}

// withClipboard opens the clipboard of the person for work and closes it after.
func withClipboard(work func(board unsafe.Pointer) *byte) (map[string]any, error) {
	board := mainSpClipboardOpen(nil)
	if board == nil {
		return nil, fmt.Errorf("cannot open system clipboard")
	}
	defer mainSpClipboardClose(board)
	return clipboardJSON(work(board))
}

// ClipboardRead reads the clipboard of the person as text, png or fileURLs.
func (implementation) ClipboardRead(kind string) (platform.ClipboardValue, error) {
	var read func(unsafe.Pointer) *byte
	switch kind {
	case "text":
		read = mainSpClipboardReadText
	case "png":
		read = mainSpClipboardReadPng
	case "fileURLs":
		read = mainSpClipboardReadFileUrls
	default:
		return platform.ClipboardValue{}, fmt.Errorf("unsupported clipboard type %s", kind)
	}
	result, err := withClipboard(read)
	if err != nil {
		return platform.ClipboardValue{}, err
	}
	if result["status"] == "absent" {
		return platform.ClipboardValue{}, nil
	}
	if err := clipboardStatus(result); err != nil {
		return platform.ClipboardValue{}, err
	}
	value := platform.ClipboardValue{Present: true, Type: kind}
	switch kind {
	case "text":
		var ok bool
		value.Text, ok = result["text"].(string)
		if !ok {
			return platform.ClipboardValue{}, fmt.Errorf("clipboard text is invalid")
		}
	case "png":
		encoded, ok := result["base64"].(string)
		if !ok {
			return platform.ClipboardValue{}, fmt.Errorf("clipboard PNG is invalid")
		}
		value.PNG, err = base64.StdEncoding.DecodeString(encoded)
		if err != nil {
			return platform.ClipboardValue{}, fmt.Errorf("clipboard PNG is invalid: %w", err)
		}
		if len(value.PNG) > 16*1024*1024 {
			return platform.ClipboardValue{}, fmt.Errorf("clipboard PNG exceeds 16 MiB")
		}
	case "fileURLs":
		items, ok := result["urls"].([]any)
		if !ok {
			return platform.ClipboardValue{}, fmt.Errorf("clipboard file URLs are invalid")
		}
		for _, item := range items {
			url, ok := item.(string)
			if !ok {
				return platform.ClipboardValue{}, fmt.Errorf("clipboard file URL is invalid")
			}
			value.URLs = append(value.URLs, url)
		}
	}
	return value, nil
}

// ClipboardWriteText writes text to the clipboard of the person.
func (implementation) ClipboardWriteText(text string) error {
	if err := withoutNul("clipboard text", text); err != nil {
		return err
	}
	result, err := withClipboard(func(board unsafe.Pointer) *byte { return mainSpClipboardWriteText(board, text) })
	if err != nil {
		return err
	}
	return clipboardStatus(result)
}
