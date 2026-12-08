package platform

import (
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var procGetHandleInformation = sys.NewLazySystemDLL("kernel32.dll").NewProc("GetHandleInformation")

// LibraryWake makes the wake of a native event ring as the Windows platform makes it: an auto-reset event object that the process
// keeps for its life. It returns the handle of the event, the set of the wake, which sets the event, and a release that leaves the
// event open, as the platform never closes its wake.
func LibraryWake() (wake int, set func() error, release func() error, err error) {
	event, err := sys.CreateEvent(nil, 0, 0, nil)
	if err != nil {
		return 0, nil, nil, err
	}
	return int(event), func() error { return sys.SetEvent(event) }, func() error { return nil }, nil
}

// WakeOpen returns nil when the wake names an open handle of the process, and the error of GetHandleInformation otherwise.
func WakeOpen(wake int) error {
	var flags uint32
	if ok, _, err := procGetHandleInformation.Call(uintptr(wake), uintptr(unsafe.Pointer(&flags))); ok == 0 {
		return err
	}
	return nil
}
