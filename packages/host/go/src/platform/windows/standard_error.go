//go:build windows

package windows

import (
	"fmt"
	"os"

	sys "golang.org/x/sys/windows"
)

// The C runtime of the process, whose descriptor 2 is the standard error of the C code in the process.
var (
	ucrt          = sys.NewLazySystemDLL("ucrtbase.dll")
	openOSHandle  = ucrt.NewProc("_open_osfhandle")
	dupDescriptor = ucrt.NewProc("_dup2")
	closeCRT      = ucrt.NewProc("_close")
)

// The flags of _open_osfhandle: every write appends, and the bytes are written as they are given.
const (
	crtAppend = 0x0008
	crtBinary = 0x8000
)

// ReplaceStandardError makes file the standard error of the process for every writer, as dup2 onto descriptor 2 does on the other
// systems: the standard handle of the process (SetStdHandle), which the Go runtime, the Rust standard library and a child that
// inherits the standard error read, os.Stderr, and descriptor 2 of the C runtime. Each holds a duplicate of the handle of file, so
// the caller closes file.
func (implementation) ReplaceStandardError(file *os.File) error {
	standard, err := duplicate(file)
	if err != nil {
		return fmt.Errorf("replace standard error: %w", err)
	}
	if err := sys.SetStdHandle(sys.STD_ERROR_HANDLE, standard); err != nil {
		return fmt.Errorf("replace standard error: SetStdHandle: %w", joinClose(err, standard))
	}
	os.Stderr = os.NewFile(uintptr(standard), file.Name())
	runtime, err := duplicate(file)
	if err != nil {
		return fmt.Errorf("replace standard error of the C runtime: %w", err)
	}
	if err := openOSHandle.Find(); err != nil {
		return fmt.Errorf("replace standard error of the C runtime: %w", joinClose(err, runtime))
	}
	// _open_osfhandle takes the handle into the descriptor that it returns, or returns -1 and leaves it.
	descriptor, _, callErr := openOSHandle.Call(uintptr(runtime), crtAppend|crtBinary)
	if int32(descriptor) == -1 {
		return fmt.Errorf("replace standard error of the C runtime: _open_osfhandle: %w", joinClose(callErr, runtime))
	}
	if descriptor == 2 {
		// The C runtime had no descriptor 2, so the handle is descriptor 2 itself.
		return nil
	}
	result, _, callErr := dupDescriptor.Call(descriptor, 2)
	// _close of the descriptor whose duplicate is descriptor 2 closes only its own handle; it returns 0, or -1 when it fails.
	closed, _, closeErr := closeCRT.Call(descriptor)
	switch {
	case int32(result) != 0 && int32(closed) != 0:
		return fmt.Errorf("replace standard error of the C runtime: _dup2: %w; _close of descriptor %d: %w", callErr, descriptor, closeErr)
	case int32(result) != 0:
		return fmt.Errorf("replace standard error of the C runtime: _dup2: %w", callErr)
	case int32(closed) != 0:
		return fmt.Errorf("replace standard error of the C runtime: _close of descriptor %d: %w", descriptor, closeErr)
	}
	return nil
}

// duplicate returns a new handle of the file for this process.
func duplicate(file *os.File) (sys.Handle, error) {
	process := sys.CurrentProcess()
	var handle sys.Handle
	if err := sys.DuplicateHandle(process, sys.Handle(file.Fd()), process, &handle, 0, false, sys.DUPLICATE_SAME_ACCESS); err != nil {
		return 0, fmt.Errorf("DuplicateHandle: %w", err)
	}
	return handle, nil
}

// joinClose closes the handle that a failed step leaves and returns the failure with the error of the close.
func joinClose(failure error, handle sys.Handle) error {
	if err := sys.CloseHandle(handle); err != nil {
		return fmt.Errorf("%w; close the duplicate: %w", failure, err)
	}
	return failure
}
