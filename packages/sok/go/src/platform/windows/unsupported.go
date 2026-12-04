//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"time"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

type windows struct{}

func init() { platform.Register(windows{}) }

func (windows) ProcessRunning(int) error {
	return errors.New("process check is not implemented on windows")
}

func (windows) ServiceProcessExists(int, time.Time) (bool, error) {
	return false, errors.New("service process inspection is not implemented on windows")
}

func (windows) Key() (string, error) {
	return "", errors.New("platform key is not implemented on windows")
}

func (windows) ExtractBundle(string, string) error {
	return errors.New("application bundles are not implemented on windows")
}

func (windows) BundleVersion(string) (string, error) {
	return "", errors.New("application bundles are not implemented on windows")
}

func (windows) IsBundle(string) (bool, error) {
	return false, errors.New("application bundles are not implemented on windows")
}

func (windows) ExecutableBundle(string) (string, error) {
	return "", errors.New("application bundles are not implemented on windows")
}

func (windows) WaitProcessEnd(int) error {
	return errors.New("waiting for a process end is not implemented on windows")
}

func (windows) CopyBundle(string, string) error {
	return errors.New("application bundles are not implemented on windows")
}

func (windows) OpenApplication(string, []string, bool) error {
	return errors.New("application bundles are not implemented on windows")
}

func (windows) MonotonicNanos() (uint64, error) {
	return 0, errors.New("the monotonic clock is not implemented on windows")
}

func (windows) LockFile(*os.File) error {
	return errors.New("file locks are not implemented on windows")
}

func (windows) TryLockFile(*os.File) (bool, error) {
	return false, errors.New("file locks are not implemented on windows")
}

func (windows) PrepareLogDirectory(path string) error {
	return fmt.Errorf("event log directory %s is not implemented on windows", path)
}

func (windows) CreateLogFile(path string) (*os.File, error) {
	return nil, fmt.Errorf("event log file %s is not implemented on windows", path)
}

func (windows) AppendLogFile(path string) (*os.File, error) {
	return nil, fmt.Errorf("event log file %s is not implemented on windows", path)
}

func (windows) CreateReplacementFile(path string) (*os.File, error) {
	return nil, fmt.Errorf("replacement file %s is not implemented on windows", path)
}

func (windows) OpenProcessLockFile(path string) (*os.File, error) {
	return nil, fmt.Errorf("process lock file %s is not implemented on windows", path)
}

func (windows) OpenAgentSetupLockFile(path string) (*os.File, error) {
	return nil, fmt.Errorf("user setup lock file %s is not implemented on windows", path)
}

func (windows) ReadOnlyVolume(path string) (bool, error) {
	return false, fmt.Errorf("the read-only flag of the volume of %s is not implemented on windows", path)
}

func (windows) RegisteredSok(string) error {
	return errors.New("application bundles are not implemented on windows")
}

func (windows) ReplaceProcess(string, []string, []string) error {
	return errors.New("process replacement is not implemented on windows")
}

func (windows) UserPath() error {
	return errors.New("user PATH registration is not implemented on windows")
}

func (windows) OwnsFolder(path string) (bool, error) {
	return false, fmt.Errorf("the owner of %s is not implemented on windows", path)
}

func (windows) UserConfigFolder(string, map[string]string) (string, error) {
	return "", errors.New("user PATH registration is not implemented on windows")
}
