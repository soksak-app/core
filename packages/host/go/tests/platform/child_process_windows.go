package platform

import "errors"

// EndChildProcess fails: Windows, a held platform, has no signal and no wait of a child process for the checks.
func EndChildProcess(int) error {
	return errors.New("the end of a child process is not supported on windows")
}
