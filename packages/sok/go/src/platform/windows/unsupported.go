//go:build windows

package windows

import (
	"errors"
)

func (windows) ReplaceProcess(string, []string, []string) error {
	return errors.New("process replacement is not implemented on windows")
}
