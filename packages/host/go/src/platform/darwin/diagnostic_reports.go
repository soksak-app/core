//go:build darwin

package darwin

import (
	"errors"
	"unsafe"
)

func (implementation) DiagnosticReportsDirectory() (string, error) {
	var failure *byte
	directory := native.SpDiagnosticReportsDirectory(&failure)
	if directory == nil {
		defer native.Free(unsafe.Pointer(failure))
		return "", errors.New(native.GoString(failure))
	}
	defer native.Free(unsafe.Pointer(directory))
	return native.GoString(directory), nil
}

// CrashRunMarks are none: a crash report of macOS names the launch and the capture of its process, which hold the moment of the run.
func (implementation) CrashRunMarks() ([]string, error) { return []string{}, nil }
