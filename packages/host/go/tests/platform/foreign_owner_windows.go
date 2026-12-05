package platform

import (
	"errors"
	"os/exec"
)

// ForeignOwnerDirectory fails: the owner check of the endpoint socket directory is not implemented on Windows.
func ForeignOwnerDirectory(string) (string, error) {
	return "", errors.New("the directory of another user is not implemented on windows")
}

// RunAsNobody fails: a process of another user is not implemented on Windows.
func RunAsNobody(*exec.Cmd) error {
	return errors.New("a process of another user is not implemented on windows")
}
