// Package platform selects how the owner program of the sweep test ends a process and keeps its process ID. The package
// platform/<os>/ of the system that builds the program registers its start with Register in init; main imports every system package,
// and the build constraints keep the package of that system only.
package platform

import "errors"

var startEnded func(executable string, args ...string) (int, error)

// Register sets the start of the system.
func Register(start func(executable string, args ...string) (int, error)) { startEnded = start }

// StartEnded starts executable with args, waits for its end, and returns its process ID, which no new process takes while this
// program runs.
func StartEnded(executable string, args ...string) (int, error) {
	if startEnded == nil {
		return 0, errors.New("no start is registered for this system")
	}
	return startEnded(executable, args...)
}
