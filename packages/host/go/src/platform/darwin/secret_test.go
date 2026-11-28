//go:build darwin

package darwin

import (
	"bytes"
	"fmt"
	"os"
	"testing"
	"time"
)

// A test writes one generic password under a service that no application uses, and removes it when the test ends.
// The service name is unique to the process and to the time of the test, so a run never reads or changes a stored secret.
// contract: settings.secret.keychain-item
func TestSecretItemIsWrittenReadOverwrittenAndRemoved(t *testing.T) {
	service := fmt.Sprintf("app.soksak.plugin-secret.test-%d-%d", os.Getpid(), time.Now().UnixNano())
	account := "test-plugin/token"
	t.Cleanup(func() {
		if err := (implementation{}).SecretDelete(service, account); err != nil {
			t.Errorf("the test item of account %s was not removed: %v", account, err)
		}
	})

	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet before the write answered found %v, %v; want no item", found, err)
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

	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete: %v", err)
	}
	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet after the delete answered found %v, %v; want no item", found, err)
	}
	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete of a missing item: %v", err)
	}
}
