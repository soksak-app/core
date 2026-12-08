package platform

import (
	"errors"
	"os"
)

// ForeignOwnerDirectory answers the folder of Windows, %SystemRoot%, which TrustedInstaller owns and no account of a person,
// administrators included; the parent is not used.
func ForeignOwnerDirectory(string) (string, error) {
	root := os.Getenv("SystemRoot")
	if root == "" {
		return "", errors.New("%SystemRoot% of the test process is not defined")
	}
	return root, nil
}
