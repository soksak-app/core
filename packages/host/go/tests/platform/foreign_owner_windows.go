package platform

import "errors"

// ForeignOwnerDirectory fails: the owner check of the endpoint socket directory is not implemented on Windows.
func ForeignOwnerDirectory(string) (string, error) {
	return "", errors.New("the directory of another user is not implemented on windows")
}
