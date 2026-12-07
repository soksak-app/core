//go:build darwin

package abi

import "testing"

// The installation of a table answers success when the library gives no failure text, and an error that names the table with
// the text when it gives one; the error keeps a copy of the text, which the library keeps.
// contract: platform.native.table-installation-answers-its-failure-text
func TestATableInstallationAnswersItsFailureText(t *testing.T) {
	if err := InstallationError("native callback registration", nil); err != nil {
		t.Fatalf("a table installation without a failure text answered %v", err)
	}
	text := []byte("the table is installed already\x00")
	err := InstallationError("native callback registration", &text[0])
	copy(text, "XXXXXXXXXXXXXXXXXXXXXXXXXXXXXX")
	if err == nil || err.Error() != "native callback registration: the table is installed already" {
		t.Fatalf("a refused table installation answered %v, want native callback registration: the table is installed already", err)
	}
}
