//go:build linux

package linux

import (
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.linux.process-footprint-goes-through-the-library
func TestTheFootprintIsTheValuesOfTheLibraryAndAFailedReadNamesItsFile(t *testing.T) {
	saved := hostProcessFootprint
	t.Cleanup(func() { hostProcessFootprint = saved })
	hostProcessFootprint = func(pid int32, values *uint64, step *int32, count, expected *uint32, negativeLedger *int32, negativeValue *int64) int32 {
		*expected = 3
		*negativeLedger = -1
		switch pid {
		case 11:
			*count = 3
			written := []uint64{70, 50, 12, 0, 8, 0, 0, 0, 90}
			for index, value := range written {
				*(*uint64)(unsafe.Add(unsafe.Pointer(values), index*8)) = value
			}
			return 0
		case 12:
			*step = 1
			return 2
		case 13:
			*step = 2
			return 13
		default:
			*count = 2
			return 0
		}
	}
	got, err := (implementation{}).ProcessFootprint(11)
	want := platform.ProcessFootprint{Total: 70, Internal: 50, Compressed: 12, Graphics: 8, Resident: 90}
	if err != nil || got != want {
		t.Fatalf("the footprint is %+v, %v, want %+v", got, err, want)
	}
	for pid, message := range map[int]string{
		12: "read /proc/12/status: no such file or directory",
		13: "read /proc/13/fdinfo: permission denied",
		14: "read /proc/14/status: 2 of 3 fields",
	} {
		if _, err := (implementation{}).ProcessFootprint(pid); err == nil || !strings.Contains(err.Error(), message) {
			t.Fatalf("the footprint of %d failed with %v, want %q", pid, err, message)
		}
	}
}
