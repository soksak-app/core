package platform

import "errors"

// MakeFifo fails: Windows, a held platform, has no FIFO path.
func MakeFifo(string) error {
	return errors.New("a FIFO path is not supported on windows")
}

// ProcessAbsent fails: Windows, a held platform, has no signal check of a process.
func ProcessAbsent(int) error {
	return errors.New("the signal check of a process is not supported on windows")
}

// ProcessPresent fails: Windows, a held platform, has no signal check of a process.
func ProcessPresent(int) error {
	return errors.New("the signal check of a process is not supported on windows")
}

// SessionOf fails: Windows, a held platform, has no session of a process.
func SessionOf(int) (int, error) {
	return 0, errors.New("the session of a process is not supported on windows")
}

// KillProcess fails: Windows, a held platform, has no signal of a process for the checks.
func KillProcess(int) error {
	return errors.New("the end of a process is not supported on windows")
}
