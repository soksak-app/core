//go:build windows

package windows

// The color space of a window for diagnostics.native.window-color-space (docs/spec/endpoint.md): the ICC profile that Windows
// associates with the display of the monitor that holds most of the window, named by the description of its desc tag and fingerprinted
// by the SHA-256 of the profile.

import (
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"
	"syscall"
	"unicode/utf16"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procCreateDCW      = gdi32.NewProc("CreateDCW")
	procGetICMProfileW = gdi32.NewProc("GetICMProfileW")
)

// displayProfile is the ICC profile of the monitor that holds the most of window, which names the colour space of the pixels that the
// desktop window manager sends to it: GetICMProfileW of a device context of that monitor names the file of the profile.
func displayProfile(window uintptr) ([]byte, error) {
	// default: MonitorFromWindow with MONITOR_DEFAULTTONEAREST always answers a monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNearest)
	info := monitorInfoEx{monitorInfo: monitorInfo{size: uint32(unsafe.Sizeof(monitorInfoEx{}))}}
	if got, _, err := procGetMonitorInfoExW.Call(monitor, uintptr(unsafe.Pointer(&info))); got == 0 {
		return nil, fmt.Errorf("the colour profile of the display of window %d: GetMonitorInfoW: %w", window, err)
	}
	device := syscall.UTF16ToString(info.device[:])
	// silent: the constant text holds no NUL, so the conversion has no error.
	driver, _ := sys.UTF16PtrFromString("DISPLAY")
	context, _, err := procCreateDCW.Call(uintptr(unsafe.Pointer(driver)), uintptr(unsafe.Pointer(&info.device[0])), 0, 0)
	if context == 0 {
		return nil, fmt.Errorf("the colour profile of the display %s: CreateDCW: %w", device, err)
	}
	profile, err := profileOf(context, device)
	if deleted, _, deleteErr := procDeleteDC.Call(context); deleted == 0 {
		err = errors.Join(err, fmt.Errorf("the device context of the display %s was not deleted: %w", device, deleteErr))
	}
	if err != nil {
		return nil, err
	}
	return profile, nil
}

// profileOf is the ICC profile that GetICMProfileW names for the device context of the display device.
func profileOf(context uintptr, device string) ([]byte, error) {
	size := uint32(syscall.MAX_PATH)
	for {
		name := make([]uint16, size)
		got, _, err := procGetICMProfileW.Call(context, uintptr(unsafe.Pointer(&size)), uintptr(unsafe.Pointer(&name[0])))
		if got == 0 && size > uint32(len(name)) {
			continue
		}
		if got == 0 {
			return nil, fmt.Errorf("the colour profile of the display %s: GetICMProfileW: %w", device, err)
		}
		path := syscall.UTF16ToString(name)
		profile, err := os.ReadFile(path)
		if err != nil {
			return nil, fmt.Errorf("the colour profile of the display %s: %w", device, err)
		}
		return profile, nil
	}
}

// profileWord reads the big-endian uint32 at offset of bytes, or names what is cut.
func profileWord(bytes []byte, offset int, what string) (uint32, error) {
	if offset < 0 || offset+4 > len(bytes) {
		return 0, fmt.Errorf("the ICC profile is cut in %s", what)
	}
	return binary.BigEndian.Uint32(bytes[offset:]), nil
}

// profileDescription is the description of an ICC profile: the text of its desc tag, a textDescriptionType (ICC.1:2001-04) or the
// first record of a multiLocalizedUnicodeType (ICC.1:2004-10). A profile without a readable, nonempty description is an error.
func profileDescription(bytes []byte) (string, error) {
	count, err := profileWord(bytes, 128, "its tag count")
	if err != nil {
		return "", err
	}
	entry := -1
	for index := 0; index < int(count) && 132+index*12+4 <= len(bytes); index++ {
		if string(bytes[132+index*12:132+index*12+4]) == "desc" {
			entry = 132 + index*12
			break
		}
	}
	if entry < 0 {
		return "", errors.New("the ICC profile has no desc tag")
	}
	offset, err := profileWord(bytes, entry+4, "the desc tag")
	if err != nil {
		return "", err
	}
	size, err := profileWord(bytes, entry+8, "the desc tag")
	if err != nil {
		return "", err
	}
	if uint64(offset)+uint64(size) > uint64(len(bytes)) || size < 4 {
		return "", errors.New("the ICC profile is cut in its desc tag")
	}
	tag := bytes[offset : offset+size]
	var text string
	switch string(tag[:4]) {
	case "desc":
		length, err := profileWord(tag, 8, "its text description")
		if err != nil {
			return "", err
		}
		if 12+uint64(length) > uint64(len(tag)) {
			return "", errors.New("the ICC profile is cut in its text description")
		}
		text = string(tag[12 : 12+length])
	case "mluc":
		records, err := profileWord(tag, 8, "its localized description")
		if err != nil {
			return "", err
		}
		if records == 0 {
			return "", errors.New("the localized description of the ICC profile has no record")
		}
		length, err := profileWord(tag, 20, "its localized description")
		if err != nil {
			return "", err
		}
		start, err := profileWord(tag, 24, "its localized description")
		if err != nil {
			return "", err
		}
		if uint64(start)+uint64(length) > uint64(len(tag)) {
			return "", errors.New("the ICC profile is cut in its localized description")
		}
		units := make([]uint16, length/2)
		for index := range units {
			units[index] = binary.BigEndian.Uint16(tag[int(start)+index*2:])
		}
		text = string(utf16.Decode(units))
	default:
		return "", errors.New("the desc tag of the ICC profile is neither desc nor mluc")
	}
	text = strings.TrimRight(text, "\x00")
	if text == "" {
		return "", errors.New("the description of the ICC profile is empty")
	}
	return text, nil
}

// WindowColorSpace answers the color space of window as {name, iccSHA256}: the description and the lowercase SHA-256 of the ICC
// profile of its display. Call it on the UI thread.
func (implementation) WindowColorSpace(window platform.Window) (string, error) {
	profile, err := displayProfile(uintptr(window))
	if err != nil {
		return "", fmt.Errorf("window color space: %w", err)
	}
	name, err := profileDescription(profile)
	if err != nil {
		return "", fmt.Errorf("window color space: %w", err)
	}
	digest := sha256.Sum256(profile)
	text, err := json.Marshal(map[string]string{"name": name, "iccSHA256": hex.EncodeToString(digest[:])})
	if err != nil {
		return "", fmt.Errorf("window color space: %w", err)
	}
	return string(text), nil
}
