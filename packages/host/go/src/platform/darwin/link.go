//go:build darwin

package darwin

import (
	"errors"
	"strings"
	"unsafe"
)

func (implementation) OpenLink(url string) error {
	// A C text ends at its first NUL, so a URL with one would open a shorter URL.
	if strings.IndexByte(url, 0) >= 0 {
		return errors.New("link URL contains a NUL byte")
	}
	value := native.CString(url)
	defer native.Free(unsafe.Pointer(value))
	failure := native.MainSpLinkOpen(value)
	if failure == nil {
		return nil
	}
	defer native.Free(unsafe.Pointer(failure))
	return errors.New(native.GoString(failure))
}
