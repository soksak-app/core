//go:build windows

package windows

import (
	"fmt"
	"os"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/watch/go/cases/platform"
)

func init() { platform.Register(descriptors{}) }

var procNtQueryInformationProcess = syscall.NewLazyDLL("ntdll.dll").NewProc("NtQueryInformationProcess")

const (
	// processHandleInformation is the PROCESSINFOCLASS that answers the handle table of a process, Windows 8 and later.
	processHandleInformation = 51
	statusInfoLengthMismatch = 0xC0000004
)

// handleEntry is PROCESS_HANDLE_TABLE_ENTRY_INFO.
type handleEntry struct {
	handleValue      uintptr
	handleCount      uintptr
	pointerCount     uintptr
	grantedAccess    uint32
	objectTypeIndex  uint32
	handleAttributes uint32
	reserved         uint32
}

type descriptors struct{}

// Count counts the open file handles of the process, which the cases compare before and after a watch: a handle of a watched
// folder and a handle of an open file are file objects. A count of every kind of handle (GetProcessHandleCount) also counts the
// threads and events that the runtime opens and keeps whether or not a watch exists, such as a thread that the Go runtime starts
// when a goroutine blocks in a system call. The object type of a file is read from a handle of the null device that the count
// opens and does not count.
func (descriptors) Count() (int, error) {
	marker, err := os.Open(os.DevNull)
	if err != nil {
		return 0, err
	}
	defer marker.Close()
	entries, err := handles()
	if err != nil {
		return 0, err
	}
	var fileType uint32
	found := false
	for _, entry := range entries {
		if entry.handleValue == marker.Fd() {
			fileType, found = entry.objectTypeIndex, true
		}
	}
	if !found {
		return 0, fmt.Errorf("the handle table of the process holds no handle %#x of %s", marker.Fd(), os.DevNull)
	}
	count := 0
	for _, entry := range entries {
		if entry.objectTypeIndex == fileType {
			count++
		}
	}
	return count - 1, nil
}

// handles reads the handle table of the process: PROCESS_HANDLE_SNAPSHOT_INFORMATION, a count and a reserved word before the
// entries.
func handles() ([]handleEntry, error) {
	process, err := syscall.GetCurrentProcess()
	if err != nil {
		return nil, err
	}
	words := 1024
	for {
		buffer := make([]uintptr, words)
		var needed uint32
		size := uintptr(words) * unsafe.Sizeof(uintptr(0))
		// silent: the NTSTATUS of the first result is the answer of the call; the second result and the last error of the system carry
		// nothing for it.
		status, _, _ := procNtQueryInformationProcess.Call(uintptr(process), processHandleInformation,
			uintptr(unsafe.Pointer(&buffer[0])), size, uintptr(unsafe.Pointer(&needed)))
		if uint32(status) == statusInfoLengthMismatch {
			// The table can grow between the two calls, so the next buffer is at least twice the answer and the buffer before.
			words = max(2*words, 2*int(needed)/int(unsafe.Sizeof(uintptr(0)))+1)
			continue
		}
		if status != 0 {
			return nil, fmt.Errorf("NtQueryInformationProcess ProcessHandleInformation: NTSTATUS %#x", uint32(status))
		}
		entries := unsafe.Slice((*handleEntry)(unsafe.Pointer(&buffer[2])), buffer[0])
		return append([]handleEntry(nil), entries...), nil
	}
}

// Limit changes nothing: Windows has no soft limit of open handles, so the case runs under the bound of the handle table of the
// process.
func (descriptors) Limit(uint64) (func() error, error) {
	return func() error { return nil }, nil
}
