//go:build darwin

package darwin

import (
	"fmt"
	"unsafe"
)

// fontReasonSize is the size of the native buffer that receives the reason of a failed font registration.
const fontReasonSize = 512

// RegisterFont registers the font data for the process through sp_font_register_data (CTFontManagerRegisterGraphicsFont with the
// process scope). The native library copies the data, so the Go slice is released after the call.
func (implementation) RegisterFont(data []byte) error {
	if len(data) == 0 {
		return fmt.Errorf("register font: the data is empty")
	}
	if err := ensureNative(); err != nil {
		return err
	}
	bytes := native.CBytes(data)
	defer native.Free(bytes)
	reason := (*byte)(native.Calloc(1, fontReasonSize))
	defer native.Free(unsafe.Pointer(reason))
	if !native.SpFontRegisterData(bytes, uint64(len(data)), reason, fontReasonSize) {
		return fmt.Errorf("register font: %s", native.GoString(reason))
	}
	return nil
}
