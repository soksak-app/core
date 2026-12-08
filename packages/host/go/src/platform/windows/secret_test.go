//go:build windows

package windows

// The secret store of Windows through the platform: a generic credential of the current user. The service of the test is unique
// to the process, and the test removes its credential, so the credentials of the person are never read or changed.

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"
)

// contract: platform.windows.secret-is-a-generic-credential
func TestSecretCredentialIsWrittenReadOverwrittenAndRemoved(t *testing.T) {
	service := fmt.Sprintf("app.soksak.plugin-secret.test-%d", os.Getpid())
	account := "test-plugin/token"
	t.Cleanup(func() {
		if err := (implementation{}).SecretDelete(service, account); err != nil {
			t.Errorf("the credential of the test was not removed: %v", err)
		}
	})

	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet before the write answered found %v, %v; want no credential", found, err)
	}

	first := []byte{0xff, 0x00, 'a'}
	if err := (implementation{}).SecretSet(service, account, first); err != nil {
		t.Fatalf("SecretSet: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || !bytes.Equal(value, first) {
		t.Fatalf("SecretGet answered %x, found %v, %v; want %x", value, found, err, first)
	}

	if err := (implementation{}).SecretSet(service, account, []byte("second")); err != nil {
		t.Fatalf("SecretSet overwrite: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || string(value) != "second" {
		t.Fatalf("SecretGet after the overwrite answered %q, found %v, %v; want \"second\"", value, found, err)
	}

	// A value beyond the blob of a credential is refused and leaves the stored value.
	want := "secret value of account " + account + " is longer than 2560 bytes"
	if err := (implementation{}).SecretSet(service, account, []byte(strings.Repeat("x", 2561))); err == nil || err.Error() != want {
		t.Fatalf("SecretSet of 2561 bytes answered %v; want %q", err, want)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || string(value) != "second" {
		t.Fatalf("SecretGet after the refused write answered %q, found %v, %v; want \"second\"", value, found, err)
	}

	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete: %v", err)
	}
	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet after the delete answered found %v, %v; want no credential", found, err)
	}
	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete of a missing credential: %v", err)
	}
}
