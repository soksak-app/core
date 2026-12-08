//go:build linux

package linux

import (
	"errors"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"strings"
)

var spDiagnosticReportsDirectory func(failure **byte) *byte

func init() { bind("sp_diagnostic_reports_directory", &spDiagnosticReportsDirectory) }

// DiagnosticReportsDirectory returns the folder in which the system writes the crash reports of the current user, as the native
// library names it.
func (implementation) DiagnosticReportsDirectory() (string, error) {
	var failure *byte
	directory := spDiagnosticReportsDirectory(&failure)
	if directory == nil {
		if failure == nil {
			return "", errors.New("the crash report folder is unknown, and the native library gave no error text")
		}
		return "", errors.New(ownedText(failure))
	}
	return ownedText(directory), nil
}

// systemBootPath is the file in which the kernel gives the identifier of the system boot, a random UUID that it makes at each boot.
const systemBootPath = "/proc/sys/kernel/random/boot_id"

// lowerHexBoot is the form of a system boot in the run ledger: the 32 lowercase hexadecimal digits of the UUID, as the journal
// writes _BOOT_ID and systemd-coredump names its files.
var lowerHexBoot = regexp.MustCompile(`^[0-9a-f]{32}$`)

// CrashRunMarks are the system boot and the process start of this process.
func (implementation) CrashRunMarks() ([]string, error) {
	data, err := os.ReadFile(systemBootPath)
	if err != nil {
		return nil, fmt.Errorf("crash run marks: %w", err)
	}
	boot := strings.ReplaceAll(strings.TrimSuffix(string(data), "\n"), "-", "")
	if !lowerHexBoot.MatchString(boot) {
		return nil, fmt.Errorf("crash run marks: %s holds %q, not a UUID of lowercase hexadecimal digits", systemBootPath, data)
	}
	stat, err := os.ReadFile("/proc/self/stat")
	if err != nil {
		return nil, fmt.Errorf("crash run marks: %w", err)
	}
	start, err := processStart(string(stat))
	if err != nil {
		return nil, fmt.Errorf("crash run marks: /proc/self/stat: %w", err)
	}
	return []string{boot, start}, nil
}

// processStart is the field starttime, the 22nd, of the stat line of a process (proc_pid_stat(5)): the time after the boot at
// which the process started, in clock ticks. The second field is the name of the process in parentheses, which can hold a space
// and a parenthesis, so the fields are counted after the last ')'; the first of them is the third, the state.
func processStart(stat string) (string, error) {
	end := strings.LastIndexByte(stat, ')')
	if end < 0 {
		return "", fmt.Errorf("the line %q has no name in parentheses", stat)
	}
	fields := strings.Fields(stat[end+1:])
	if len(fields) < 20 {
		return "", fmt.Errorf("the line %q has no field 22", stat)
	}
	start := fields[19]
	if _, err := strconv.ParseUint(start, 10, 64); err != nil {
		return "", fmt.Errorf("the field 22 %q is not a start time: %w", start, err)
	}
	return start, nil
}
