//go:build linux

package linux

// The footprint of a process and its parts are the counters of /proc/<pid> that hostProcessFootprint of the library reads
// (host_api_process_footprint.h): the resident anonymous memory, the swapped memory and the resident size of the status and the
// resident memory of the DRM clients of fdinfo. Linux keeps no purgeable, media, network or neural memory of a process.

import (
	"fmt"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var hostProcessFootprint func(pid int32, values *uint64, step *int32, count, expected *uint32, negativeLedger *int32,
	negativeValue *int64) int32

func init() {
	bind("hostProcessFootprint", &hostProcessFootprint)
}

// ProcessFootprint returns the footprint of the process pid and its parts (KB). The error names the file whose read failed and
// the reason of the kernel, which the Rust host also names.
func (implementation) ProcessFootprint(pid int) (platform.ProcessFootprint, error) {
	var values [9]uint64
	var step, negativeLedger int32
	var count, expected uint32
	var negativeValue int64
	if code := hostProcessFootprint(int32(pid), &values[0], &step, &count, &expected, &negativeLedger, &negativeValue); code != 0 {
		file := [...]string{1: "status", 2: "fdinfo"}[step]
		return platform.ProcessFootprint{}, fmt.Errorf("read /proc/%d/%s: %s", pid, file, syscall.Errno(code).Error())
	}
	if count < expected {
		return platform.ProcessFootprint{}, fmt.Errorf("read /proc/%d/status: %d of %d fields", pid, count, expected)
	}
	return platform.ProcessFootprint{
		Total: values[0], Internal: values[1], Compressed: values[2], Purgeable: values[3],
		Graphics: values[4], Media: values[5], Network: values[6], Neural: values[7], Resident: values[8],
	}, nil
}
