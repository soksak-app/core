package platform

import "errors"

// ForeignOwnerDirectory fails: the owner check of the home of the user PATH registration is not implemented on Windows.
func ForeignOwnerDirectory(string) (string, error) {
	return "", errors.New("the directory of another user is not implemented on windows")
}
