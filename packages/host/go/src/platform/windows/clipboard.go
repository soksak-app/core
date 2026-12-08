//go:build windows

package windows

// The clipboard of the person through the clipboard functions of user32 (docs/spec/hosts.md#windows-state): a read of text is
// CF_UNICODETEXT, of png the format registered as PNG and of fileURLs the paths of CF_HDROP as the file URLs of a file drop, and a write of text puts
// CF_UNICODETEXT. The conversions of the bytes of each format are functions of data, which the tests judge; the system calls only
// move those bytes.

import (
	"encoding/binary"
	"errors"
	"fmt"
	"runtime"
	"strings"
	"unicode/utf16"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

const (
	cfUnicodeText = 13
	cfHDrop       = 15
	gmemMoveable  = 0x0002
	// clipboardPNGLimit is the largest PNG of a read, as on the other systems.
	clipboardPNGLimit = 16 * 1024 * 1024
	// dropFilesHeader is the size of DROPFILES: pFiles, the point pt, fNC and fWide.
	dropFilesHeader = 20
)

var (
	procOpenClipboard              = user32.NewProc("OpenClipboard")
	procCloseClipboard             = user32.NewProc("CloseClipboard")
	procEmptyClipboard             = user32.NewProc("EmptyClipboard")
	procGetClipboardData           = user32.NewProc("GetClipboardData")
	procSetClipboardData           = user32.NewProc("SetClipboardData")
	procIsClipboardFormatAvailable = user32.NewProc("IsClipboardFormatAvailable")
	procRegisterClipboardFormatW   = user32.NewProc("RegisterClipboardFormatW")
	procClipboardGlobalAlloc       = kernel32.NewProc("GlobalAlloc")
	procClipboardGlobalFree        = kernel32.NewProc("GlobalFree")
	procClipboardGlobalLock        = kernel32.NewProc("GlobalLock")
	procClipboardGlobalUnlock      = kernel32.NewProc("GlobalUnlock")
	procClipboardGlobalSize        = kernel32.NewProc("GlobalSize")
)

// clipboardText is the text of the units of CF_UNICODETEXT up to the first NUL.
func clipboardText(units []uint16) string {
	for i, unit := range units {
		if unit == 0 {
			units = units[:i]
			break
		}
	}
	return string(utf16.Decode(units))
}

// clipboardTextUnits are the units of CF_UNICODETEXT for text, with the NUL that ends them; a text with a NUL is refused.
func clipboardTextUnits(text string) ([]uint16, error) {
	if strings.IndexByte(text, 0) >= 0 {
		return nil, errors.New("clipboard text holds a NUL character")
	}
	return append(utf16.Encode([]rune(text)), 0), nil
}

// clipboardPNG is the PNG of the clipboard, refused above the limit.
func clipboardPNG(data []byte) ([]byte, error) {
	if len(data) > clipboardPNGLimit {
		return nil, errors.New("clipboard PNG exceeds 16 MiB")
	}
	return data, nil
}

// dropFileURLs are the paths of a DROPFILES as the file URLs of a file drop (fileURL of file_drop.go). The paths start at pFiles and are wide texts, each ended by a NUL, with a
// second NUL after the last.
func dropFileURLs(data []byte) ([]string, error) {
	if len(data) < dropFilesHeader {
		return nil, errors.New("the file list of the clipboard is shorter than its header")
	}
	offset := int(binary.LittleEndian.Uint32(data[0:4]))
	if binary.LittleEndian.Uint32(data[16:20]) == 0 {
		return nil, errors.New("the file list of the clipboard does not hold wide characters")
	}
	if offset < dropFilesHeader || offset > len(data) {
		return nil, errors.New("the file list of the clipboard starts outside its data")
	}
	units := make([]uint16, (len(data)-offset)/2)
	for i := range units {
		units[i] = binary.LittleEndian.Uint16(data[offset+2*i:])
	}
	urls := []string{}
	start := 0
	for i, unit := range units {
		if unit != 0 {
			continue
		}
		if i == start {
			return urls, nil
		}
		address, err := fileURL(string(utf16.Decode(units[start:i])))
		if err != nil {
			return nil, err
		}
		urls = append(urls, address)
		start = i + 1
	}
	return nil, errors.New("the file list of the clipboard has no end")
}

// openClipboard opens the clipboard for owner, which is 0 for a read.
func openClipboard(owner uintptr) error {
	if opened, _, err := procOpenClipboard.Call(owner); opened == 0 {
		return fmt.Errorf("OpenClipboard: %w", err)
	}
	return nil
}

// clipboardBytes are the bytes of the global memory of the format of the open clipboard, or nil when it holds none.
func clipboardBytes(format uintptr) ([]byte, error) {
	// default: IsClipboardFormatAvailable answers zero when the clipboard holds no data of the format, which is the answer nil.
	if available, _, _ := procIsClipboardFormatAvailable.Call(format); available == 0 {
		return nil, nil
	}
	memory, _, err := procGetClipboardData.Call(format)
	if memory == 0 {
		return nil, fmt.Errorf("GetClipboardData: %w", err)
	}
	size, _, err := procClipboardGlobalSize.Call(memory)
	if size == 0 {
		return nil, fmt.Errorf("GlobalSize: %w", err)
	}
	base, _, err := procClipboardGlobalLock.Call(memory)
	if base == 0 {
		return nil, fmt.Errorf("GlobalLock: %w", err)
	}
	defer procClipboardGlobalUnlock.Call(memory)
	data := make([]byte, size)
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&data[0])), base, size)
	return data, nil
}

// ClipboardRead reads the clipboard of the person as text, png or fileURLs.
func (implementation) ClipboardRead(kind string) (platform.ClipboardValue, error) {
	var format uintptr
	switch kind {
	case "text":
		format = cfUnicodeText
	case "png":
		// default: UTF16PtrFromString fails only for a text that holds NUL, and "PNG" holds none.
		name, _ := sys.UTF16PtrFromString("PNG")
		registered, _, err := procRegisterClipboardFormatW.Call(uintptr(unsafe.Pointer(name)))
		if registered == 0 {
			return platform.ClipboardValue{}, fmt.Errorf("RegisterClipboardFormatW: %w", err)
		}
		format = registered
	case "fileURLs":
		format = cfHDrop
	default:
		return platform.ClipboardValue{}, fmt.Errorf("unsupported clipboard type %s", kind)
	}
	if err := openClipboard(0); err != nil {
		return platform.ClipboardValue{}, err
	}
	data, err := clipboardBytes(format)
	procCloseClipboard.Call()
	if err != nil || data == nil {
		return platform.ClipboardValue{}, err
	}
	value := platform.ClipboardValue{Present: true, Type: kind}
	switch kind {
	case "text":
		units := make([]uint16, len(data)/2)
		for i := range units {
			units[i] = binary.LittleEndian.Uint16(data[2*i:])
		}
		value.Text = clipboardText(units)
	case "png":
		if value.PNG, err = clipboardPNG(data); err != nil {
			return platform.ClipboardValue{}, err
		}
	case "fileURLs":
		if value.URLs, err = dropFileURLs(data); err != nil {
			return platform.ClipboardValue{}, err
		}
	}
	return value, nil
}

// ClipboardWriteText writes text to the clipboard of the person. Windows refuses SetClipboardData to a process that opened the
// clipboard without a window, so the write opens it with a message-only window, which it creates and destroys on this thread.
func (implementation) ClipboardWriteText(text string) error {
	units, err := clipboardTextUnits(text)
	if err != nil {
		return err
	}
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	// default: UTF16PtrFromString fails only for a text that holds NUL, and "STATIC" holds none.
	class, _ := sys.UTF16PtrFromString("STATIC")
	const hwndMessage = ^uintptr(2) // HWND_MESSAGE, (HWND)-3
	owner, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, 0, 0, 0, 0, 0, hwndMessage, 0, 0, 0)
	if owner == 0 {
		return fmt.Errorf("clipboard write: CreateWindowExW of the message-only window: %w", err)
	}
	defer procDestroyWindow.Call(owner)
	memory, _, err := procClipboardGlobalAlloc.Call(gmemMoveable, uintptr(2*len(units)))
	if memory == 0 {
		return fmt.Errorf("clipboard write: GlobalAlloc: %w", err)
	}
	base, _, err := procClipboardGlobalLock.Call(memory)
	if base == 0 {
		procClipboardGlobalFree.Call(memory)
		return fmt.Errorf("clipboard write: GlobalLock: %w", err)
	}
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(base, uintptr(unsafe.Pointer(&units[0])), uintptr(2*len(units)))
	procClipboardGlobalUnlock.Call(memory)
	if err := openClipboard(owner); err != nil {
		procClipboardGlobalFree.Call(memory)
		return err
	}
	defer procCloseClipboard.Call()
	if emptied, _, err := procEmptyClipboard.Call(); emptied == 0 {
		procClipboardGlobalFree.Call(memory)
		return fmt.Errorf("EmptyClipboard: %w", err)
	}
	// The system owns the memory after SetClipboardData succeeded.
	if set, _, err := procSetClipboardData.Call(cfUnicodeText, memory); set == 0 {
		procClipboardGlobalFree.Call(memory)
		return fmt.Errorf("SetClipboardData: %w", err)
	}
	return nil
}
