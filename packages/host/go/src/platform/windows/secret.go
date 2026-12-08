//go:build windows

package windows

// The secret store of Windows: one generic credential of the Credential Manager of the current user for each service and account
// (docs/spec/settings.md#secret-settings). The credential has the target name <service>/<account>, the user name of the account
// and the persistence of the local machine, and its blob holds the bytes of the value, so it belongs to the user, stays across
// logons, roams to no other computer, and the system encrypts it under the logon of the user, as an item of the login keychain of
// macOS is. The calls run on the calling thread and start no subprocess.

import (
	"errors"
	"fmt"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	advapi32       = sys.NewLazySystemDLL("advapi32.dll")
	procCredWrite  = advapi32.NewProc("CredWriteW")
	procCredRead   = advapi32.NewProc("CredReadW")
	procCredDelete = advapi32.NewProc("CredDeleteW")
	procCredFree   = advapi32.NewProc("CredFree")
)

const (
	// credTypeGeneric is CRED_TYPE_GENERIC, a credential that only the application that wrote it reads.
	credTypeGeneric = 1
	// credPersistLocalMachine is CRED_PERSIST_LOCAL_MACHINE: the credential stays across logons on this computer and roams to no
	// other.
	credPersistLocalMachine = 2
	// credMaxBlobSize is CRED_MAX_CREDENTIAL_BLOB_SIZE, the bytes that the blob of a credential holds at most.
	credMaxBlobSize = 5 * 512
)

// credential is CREDENTIALW of wincred.h.
type credential struct {
	Flags              uint32
	Type               uint32
	TargetName         *uint16
	Comment            *uint16
	LastWritten        sys.Filetime
	CredentialBlobSize uint32
	CredentialBlob     *byte
	Persist            uint32
	AttributeCount     uint32
	Attributes         uintptr
	TargetAlias        *uint16
	UserName           *uint16
}

// secretTarget is the target name of the credential of service and account, and the account as UTF-16, or the error of a text with
// a NUL.
func secretTarget(service, account string) (target, user *uint16, err error) {
	if target, err = sys.UTF16PtrFromString(service + "/" + account); err != nil {
		return nil, nil, fmt.Errorf("secret service %q and account %q: %w", service, account, err)
	}
	if user, err = sys.UTF16PtrFromString(account); err != nil {
		return nil, nil, fmt.Errorf("secret account %q: %w", account, err)
	}
	return target, user, nil
}

// SecretSet writes value as the credential of service and account, replacing an earlier value. A value beyond the blob of a
// credential is refused and changes nothing.
func (implementation) SecretSet(service, account string, value []byte) error {
	if len(value) > credMaxBlobSize {
		return fmt.Errorf("secret value of account %s is longer than %d bytes", account, credMaxBlobSize)
	}
	target, user, err := secretTarget(service, account)
	if err != nil {
		return err
	}
	written := credential{
		Type:               credTypeGeneric,
		TargetName:         target,
		CredentialBlobSize: uint32(len(value)),
		Persist:            credPersistLocalMachine,
		UserName:           user,
	}
	if len(value) > 0 {
		written.CredentialBlob = &value[0]
	}
	if ok, _, err := procCredWrite.Call(uintptr(unsafe.Pointer(&written)), 0); ok == 0 {
		return fmt.Errorf("secret account %s: %w", account, err)
	}
	return nil
}

// SecretGet returns the value of the credential of service and account. found is false when no credential exists.
func (implementation) SecretGet(service, account string) (value []byte, found bool, err error) {
	target, _, err := secretTarget(service, account)
	if err != nil {
		return nil, false, err
	}
	var read *credential
	if ok, _, err := procCredRead.Call(uintptr(unsafe.Pointer(target)), credTypeGeneric, 0, uintptr(unsafe.Pointer(&read))); ok == 0 {
		if errors.Is(err, sys.ERROR_NOT_FOUND) {
			return nil, false, nil
		}
		return nil, false, fmt.Errorf("secret account %s: %w", account, err)
	}
	// CredFree returns nothing.
	defer procCredFree.Call(uintptr(unsafe.Pointer(read)))
	value = make([]byte, read.CredentialBlobSize)
	if read.CredentialBlobSize > 0 {
		copy(value, unsafe.Slice(read.CredentialBlob, read.CredentialBlobSize))
	}
	return value, true, nil
}

// SecretDelete removes the credential of service and account. A missing credential is not an error.
func (implementation) SecretDelete(service, account string) error {
	target, _, err := secretTarget(service, account)
	if err != nil {
		return err
	}
	if ok, _, err := procCredDelete.Call(uintptr(unsafe.Pointer(target)), credTypeGeneric, 0); ok == 0 && !errors.Is(err, sys.ERROR_NOT_FOUND) {
		return fmt.Errorf("secret account %s: %w", account, err)
	}
	return nil
}
