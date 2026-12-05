//go:build linux

package linux

import "errors"

var spDiagnosticReportsDirectory func(failure **byte) *byte

func init() { bind("sp_diagnostic_reports_directory", &spDiagnosticReportsDirectory) }

// DiagnosticReportsDirectory returns the folder in which the system writes the crash reports of the current user, as the native
// library names it.
func (implementation) DiagnosticReportsDirectory() (string, error) {
	var failure *byte
	directory := spDiagnosticReportsDirectory(&failure)
	if directory == nil {
		if failure == nil {
			return "", errors.New("the crash report folder is unknown, and the native library gave no error text")
		}
		return "", errors.New(ownedText(failure))
	}
	return ownedText(directory), nil
}
