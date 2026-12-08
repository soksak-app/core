package platform

import (
	"errors"
	"fmt"
	"runtime"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

var (
	// clsidDestinationList and iidCustomDestinationList are the jump list of the shell and its interface ICustomDestinationList.
	clsidDestinationList     = sys.GUID{Data1: 0x77f10cf0, Data2: 0x3db5, Data3: 0x4966, Data4: [8]byte{0xb5, 0x20, 0xb7, 0xc5, 0x4f, 0xd3, 0x5e, 0xd6}}
	iidCustomDestinationList = sys.GUID{Data1: 0x6332debf, Data2: 0x87b5, Data3: 0x4670, Data4: [8]byte{0x90, 0xc0, 0x5e, 0x57, 0xb4, 0x08, 0xa4, 0x9e}}
	procCoCreateInstance     = sys.NewLazySystemDLL("ole32.dll").NewProc("CoCreateInstance")
	procRtlMoveMemory        = sys.NewLazySystemDLL("kernel32.dll").NewProc("RtlMoveMemory")
)

const (
	// classContextInProcess is CLSCTX_INPROC_SERVER.
	classContextInProcess = 0x1
	// slotRelease and slotDeleteList are the vtable slots of IUnknown::Release and ICustomDestinationList::DeleteList.
	slotRelease    = 2
	slotDeleteList = 10
)

// RemoveApplicationRegistration removes what the host leaves for the user when a test sets the application identifier identifier
// through SetApplicationIdentifier and installs its Dock menu: the registration of the identifier for toasts under
// HKEY_CURRENT_USER\Software\Classes\AppUserModelId and the jump list of the identifier. A registration or a jump list that does not
// exist is no error.
func RemoveApplicationRegistration(identifier string) error {
	err := registry.DeleteKey(registry.CURRENT_USER, `Software\Classes\AppUserModelId\`+identifier)
	if errors.Is(err, sys.ERROR_FILE_NOT_FOUND) {
		err = nil
	}
	if err != nil {
		err = fmt.Errorf("the registration of %s: %w", identifier, err)
	}
	return errors.Join(err, deleteJumpList(identifier))
}

// deleteJumpList deletes the jump list of identifier in a COM apartment of a thread of its own.
func deleteJumpList(identifier string) error {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		return fmt.Errorf("the jump list of %s: COM apartment: %w", identifier, err)
	}
	defer sys.CoUninitialize()
	var list uintptr
	// silent: CoCreateInstance reports its failure in the HRESULT that it returns, which is checked, and not through GetLastError.
	result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(&clsidDestinationList)), 0, classContextInProcess,
		uintptr(unsafe.Pointer(&iidCustomDestinationList)), uintptr(unsafe.Pointer(&list)))
	if int32(result) < 0 {
		return fmt.Errorf("the jump list of %s: DestinationList: %w", identifier, sys.Errno(result))
	}
	defer comCall(list, slotRelease)
	text, err := sys.UTF16PtrFromString(identifier)
	if err != nil {
		return fmt.Errorf("the jump list of %s: %w", identifier, err)
	}
	if result := comCall(list, slotDeleteList, uintptr(unsafe.Pointer(text))); int32(result) < 0 {
		return fmt.Errorf("the jump list of %s: DeleteList: %w", identifier, sys.Errno(result))
	}
	return nil
}

// comCall calls the method in slot of the vtable of object with the arguments, and returns its HRESULT.
func comCall(object uintptr, slot int, args ...uintptr) uintptr {
	vtable := readAddress(object)
	method := readAddress(vtable + uintptr(slot)*unsafe.Sizeof(uintptr(0)))
	// silent: a COM method reports its failure in the HRESULT that it returns, and not through GetLastError.
	result, _, _ := syscall.SyscallN(method, append([]uintptr{object}, args...)...)
	return result
}

// readAddress reads the address-sized value at address. The address is memory of COM and not of Go, so Go never turns it into a
// pointer: the system copies the value into a variable of Go.
func readAddress(address uintptr) uintptr {
	var value uintptr
	// silent: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&value)), address, unsafe.Sizeof(value))
	return value
}
