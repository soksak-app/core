//go:build darwin

package darwin

// The heartbeat and the sample of a stall of the host on macOS: the native library answers the heartbeat on the main thread in C
// and reads the state of the main run loop (stall_watch.h), and the system tool `sample` writes the stacks of every thread of this
// process.

import (
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"strings"
)

// SampleThreads writes the stacks of the threads of this process, sampled for one second, into path.
func (implementation) SampleThreads(path string) error {
	output, err := exec.Command("/usr/bin/sample", strconv.Itoa(os.Getpid()), "1", "-file", path).CombinedOutput()
	if err != nil {
		return fmt.Errorf("/usr/bin/sample: %w: %s", err, strings.TrimSpace(string(output)))
	}
	return nil
}

func (implementation) StallHeartbeat() (uint64, uint64) {
	var now, answered uint64
	native.SpStallHeartbeat(&now, &answered)
	return uint64(now), uint64(answered)
}

func (implementation) StallSchedule() (int32, uint64, error) {
	var priority int32
	var cpu uint64
	if code := native.SpStallSchedule(&priority, &cpu); code != 0 {
		return 0, 0, fmt.Errorf("process schedule: errno %d", code)
	}
	return priority, cpu, nil
}

func (implementation) StallMainStack() (string, error) {
	buffer := make([]byte, 16384)
	length := native.SpStallMainStack(&buffer[0], int32(len(buffer)))
	if length > int32(len(buffer)) {
		buffer = make([]byte, length)
		length = native.SpStallMainStack(&buffer[0], int32(len(buffer)))
	}
	if length < 0 || length > int32(len(buffer)) {
		return "", fmt.Errorf("the main thread cannot be read")
	}
	return string(buffer[:length]), nil
}

func (implementation) StallAwaitAwake() {
	native.SpStallAwaitAwake()
}
