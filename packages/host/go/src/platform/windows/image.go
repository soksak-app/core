//go:build windows

package windows

// The transfer images of Windows: a section backed by the paging file, whose handle in the process of the supplier the host
// duplicates into its own process (docs/spec/native-surfaces.md#image-frames-on-windows). The host opens the supplier process once
// for its transport, so its process id names no other process while the host holds it.

import (
	"fmt"
	"net"
	"os"
	"unsafe"

	"golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// procNtQuerySection is NtQuerySection of ntdll, which reads the allocation attributes and the size of a section; no function of
// the Windows API reads them (docs/operations/private-native-apis.md).
var procNtQuerySection = windows.NewLazySystemDLL("ntdll.dll").NewProc("NtQuerySection")

// procGetSystemInfo is GetSystemInfo of kernel32, which reads the page size; golang.org/x/sys/windows does not declare it, and
// syscall.Getpagesize answers a constant.
var procGetSystemInfo = kernel32.NewProc("GetSystemInfo")

// systemInfo is SYSTEM_INFO.
type systemInfo struct {
	processorArchitecture, reserved   uint16
	pageSize                          uint32
	minimumAddress, maximumAddress    uintptr
	activeProcessorMask               uintptr
	numberOfProcessors                uint32
	processorType                     uint32
	allocationGranularity             uint32
	processorLevel, processorRevision uint16
}

// pageSize is the page size of the system, to which the memory manager rounds up the size of a section of the paging file.
var pageSize = func() int64 {
	var information systemInfo
	// silent: GetSystemInfo returns no value and cannot fail.
	procGetSystemInfo.Call(uintptr(unsafe.Pointer(&information)))
	return int64(information.pageSize)
}()

// sectionSize is the MaximumSize that NtQuerySection reads for a section of the paging file of size bytes: the size rounded up to
// the page size.
func sectionSize(size int64) int64 {
	return (size + pageSize - 1) / pageSize * pageSize
}

const (
	// sectionQuery and sectionMapRead are the access rights SECTION_QUERY and SECTION_MAP_READ of a section.
	sectionQuery   = 0x0001
	sectionMapRead = 0x0004
	// secFile and secImage are the allocation attributes SEC_FILE and SEC_IMAGE of a section of a file.
	secFile  = 0x00800000
	secImage = 0x01000000
	// sectionBasicInformationClass is SectionBasicInformation of SECTION_INFORMATION_CLASS.
	sectionBasicInformationClass = 0
	// imageSideLimit is the largest width and height of a frame.
	imageSideLimit = 32767
)

// sectionBasicInformation is SECTION_BASIC_INFORMATION.
type sectionBasicInformation struct {
	base                 uintptr
	allocationAttributes uint32
	maximumSize          int64
}

// imageSupplier is the process of a supplier of transfer images, opened with PROCESS_DUP_HANDLE.
type imageSupplier struct {
	process windows.Handle
}

// Close closes the handle of the supplier process.
func (supplier *imageSupplier) Close() error {
	if err := windows.CloseHandle(supplier.process); err != nil {
		return fmt.Errorf("close the image supplier process: %w", err)
	}
	return nil
}

// ImageTokenKind is the token kind of the images of Windows: the handle of a section in the process of the supplier.
func (implementation) ImageTokenKind() string { return "section" }

// openImageSupplier opens the process pid with PROCESS_DUP_HANDLE.
func openImageSupplier(pid int) (platform.ImageSupplier, error) {
	process, err := windows.OpenProcess(windows.PROCESS_DUP_HANDLE, false, uint32(pid))
	if err != nil {
		return nil, fmt.Errorf("cannot open the image supplier process %d: %w", pid, err)
	}
	return &imageSupplier{process: process}, nil
}

// ChildImageSupplier opens the sidecar process pid that the host started.
func (implementation) ChildImageSupplier(pid int) (platform.ImageSupplier, error) {
	return openImageSupplier(pid)
}

// ServiceImageSupplier opens the server process of the pipe of conn, which GetNamedPipeServerProcessId reads from the pipe.
func (implementation) ServiceImageSupplier(conn net.Conn) (platform.ImageSupplier, error) {
	pipe, ok := conn.(interface{ Fd() uintptr })
	if !ok {
		return nil, fmt.Errorf("the service connection is a %T, not a named pipe", conn)
	}
	var pid uint32
	if err := windows.GetNamedPipeServerProcessId(windows.Handle(pipe.Fd()), &pid); err != nil {
		return nil, fmt.Errorf("cannot read the server process of the service connection: %w", err)
	}
	return openImageSupplier(int(pid))
}

// TakeImageSection duplicates the section handle of supplier into this process with SECTION_QUERY and SECTION_MAP_READ and checks
// it: a handle that cannot be duplicated is notFound, an object that is not a section or a section of a file is unsupported, and a
// size outside 1 to 32767 or a section whose size is not width × 4 × height bytes rounded up to the page size is size. The host
// reads only the first width × 4 × height bytes of the section.
func (implementation) TakeImageSection(supplier platform.ImageSupplier, handle uint64, width, height int) (*os.File, *platform.ImageRefusal) {
	source, ok := supplier.(*imageSupplier)
	if !ok {
		return nil, &platform.ImageRefusal{Reason: "notFound", Text: fmt.Sprintf("the image supplier is a %T, not a process of windows", supplier)}
	}
	var duplicate windows.Handle
	if err := windows.DuplicateHandle(source.process, windows.Handle(handle), windows.CurrentProcess(), &duplicate,
		sectionQuery|sectionMapRead, false, 0); err != nil {
		return nil, &platform.ImageRefusal{Reason: "notFound", Text: fmt.Sprintf("handle %d of the supplier cannot be duplicated: %v", handle, err)}
	}
	image := os.NewFile(uintptr(duplicate), "section")
	refuse := func(reason, text string) (*os.File, *platform.ImageRefusal) {
		if err := image.Close(); err != nil {
			text = fmt.Sprintf("%s; close the duplicate: %v", text, err)
		}
		return nil, &platform.ImageRefusal{Reason: reason, Text: text}
	}
	var information sectionBasicInformation
	// silent: an NT function reports its outcome in the NTSTATUS that it returns, which is checked, and sets no last error.
	status, _, _ := procNtQuerySection.Call(uintptr(duplicate), sectionBasicInformationClass, uintptr(unsafe.Pointer(&information)),
		unsafe.Sizeof(information), 0)
	if int32(status) < 0 {
		return refuse("unsupported", fmt.Sprintf("handle %d names no section: NTSTATUS %#x", handle, uint32(status)))
	}
	if information.allocationAttributes&(secFile|secImage) != 0 {
		return refuse("unsupported", fmt.Sprintf("handle %d names a section of a file, not of the paging file", handle))
	}
	if width < 1 || width > imageSideLimit || height < 1 || height > imageSideLimit {
		return refuse("size", fmt.Sprintf("the size %d × %d is outside 1 to %d", width, height, imageSideLimit))
	}
	if want := int64(width) * 4 * int64(height); information.maximumSize != sectionSize(want) {
		return refuse("size", fmt.Sprintf("the section holds %d bytes, not %d × 4 × %d = %d rounded up to the page size %d = %d",
			information.maximumSize, width, height, want, pageSize, sectionSize(want)))
	}
	return image, nil
}
