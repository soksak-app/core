// Package platform selects how the fixture sok of the tests of runSokProcessWait tells whether a process runs. The package
// platform/<os>/ of the system that builds the program registers its test with Register in init; main imports every system package,
// and the build constraints keep the package of that system only.
package platform

import "errors"

var runs func(pid int) (bool, error)

// Register sets the test of the system.
func Register(test func(pid int) (bool, error)) { runs = test }

// Runs tells whether the process pid runs.
func Runs(pid int) (bool, error) {
	if runs == nil {
		return false, errors.New("no process test is registered for this system")
	}
	return runs(pid)
}
