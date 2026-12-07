//go:build darwin

package abi

import (
	"fmt"
	"unsafe"
)

// InstallationError is the answer of the installation of a table of the native library: nil when the library gives no failure
// text, and an error `<table>: <text>` that names the table when it gives one. The library keeps its text, so the error holds a
// copy of the bytes before its NUL byte.
func InstallationError(table string, failure *byte) error {
	if failure == nil {
		return nil
	}
	length := 0
	for *(*byte)(unsafe.Add(unsafe.Pointer(failure), length)) != 0 {
		length++
	}
	return fmt.Errorf("%s: %s", table, string(unsafe.Slice(failure, length)))
}
