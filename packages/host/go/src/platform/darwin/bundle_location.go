//go:build darwin

package darwin

import (
	"errors"
	"unsafe"
)

func (implementation) BundleOriginalPath(path string) (string, error) {
	value := native.CString(path)
	defer native.Free(unsafe.Pointer(value))
	var failure *byte
	original := native.HostBundleOriginalPath(value, &failure)
	if original == nil {
		defer native.Free(unsafe.Pointer(failure))
		return "", errors.New(native.GoString(failure))
	}
	defer native.Free(unsafe.Pointer(original))
	return native.GoString(original), nil
}
