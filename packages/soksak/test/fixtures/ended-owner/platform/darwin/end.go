//go:build darwin

package darwin

import (
	"os"

	"endedowner/platform"
)

func init() { platform.Register(startEnded) }

// startEnded starts the process and reaps it. The system hands out process IDs in increasing order and takes an ID again only after
// it has used the others, so the ID of the reaped process stays free while the test runs.
func startEnded(executable string, args ...string) (int, error) {
	process, err := os.StartProcess(executable, append([]string{executable}, args...), &os.ProcAttr{})
	if err != nil {
		return 0, err
	}
	pid := process.Pid
	if _, err := process.Wait(); err != nil {
		return 0, err
	}
	return pid, nil
}
