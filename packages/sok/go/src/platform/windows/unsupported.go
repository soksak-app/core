//go:build windows

package windows

import (
	"errors"
	"fmt"
)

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

func (windows) CopyBundle(string, string) error {
	return errors.New("application bundles are not implemented on windows")
}

func (windows) OpenApplication(string, []string, bool) error {
	return errors.New("application bundles are not implemented on windows")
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
