//go:build windows

package windows

// The footprint of a process on Windows is the private commit that GetProcessMemoryInfo reads with its working set
// (docs/spec/performance-trace.md).

import (
	"errors"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"golang.org/x/sys/windows"
)

// procGetProcessMemoryInfo is K32GetProcessMemoryInfo of kernel32, the GetProcessMemoryInfo of psapi, which x/sys/windows does not
// declare.
var procGetProcessMemoryInfo = kernel32.NewProc("K32GetProcessMemoryInfo")

// processMemoryCountersEx is PROCESS_MEMORY_COUNTERS_EX.
type processMemoryCountersEx struct {
	cb                         uint32
	PageFaultCount             uint32
	PeakWorkingSetSize         uintptr
	WorkingSetSize             uintptr
	QuotaPeakPagedPoolUsage    uintptr
	QuotaPagedPoolUsage        uintptr
	QuotaPeakNonPagedPoolUsage uintptr
	QuotaNonPagedPoolUsage     uintptr
	PagefileUsage              uintptr
	PeakPagefileUsage          uintptr
	PrivateUsage               uintptr
}

// ProcessFootprint returns the footprint of the process pid (KB, rounded down): the total and its internal part are the private
// commit, the memory that only the process holds, resident or in the page file, and the resident size is the working set of the
// same reading. Windows reports no compressed, purgeable or tagged memory of a process, so those parts are 0. The error names the
// call that failed and the pid.
func (implementation) ProcessFootprint(pid int) (footprint platform.ProcessFootprint, err error) {
	process, err := windows.OpenProcess(windows.PROCESS_QUERY_LIMITED_INFORMATION, false, uint32(pid))
	if err != nil {
		return platform.ProcessFootprint{}, fmt.Errorf("OpenProcess %d: %w", pid, err)
	}
	defer func() {
		if closeErr := windows.CloseHandle(process); closeErr != nil {
			err = errors.Join(err, fmt.Errorf("CloseHandle %d: %w", pid, closeErr))
		}
	}()
	var counters processMemoryCountersEx
	counters.cb = uint32(unsafe.Sizeof(counters))
	if ok, _, callErr := procGetProcessMemoryInfo.Call(uintptr(process), uintptr(unsafe.Pointer(&counters)), uintptr(counters.cb)); ok == 0 {
		return platform.ProcessFootprint{}, fmt.Errorf("GetProcessMemoryInfo %d: %w", pid, callErr)
	}
	private := uint64(counters.PrivateUsage) / 1024
	return platform.ProcessFootprint{Total: private, Internal: private, Resident: uint64(counters.WorkingSetSize) / 1024}, nil
}
