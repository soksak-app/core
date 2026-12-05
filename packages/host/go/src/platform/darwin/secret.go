//go:build darwin

package darwin

// The keychain generic password of a secret setting is written by the native library (packages/native/src/platform/darwin/secret.m), which calls
// Security.framework. The Go host calls it through the native binding and not through keybase/go-keychain: that module needs cgo,
// and apps/mygo imports this package and must build with CGO_ENABLED=0 (docs/spec/hosts.md#platform-interface).

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"unsafe"
)

// secretResult is the UTF-8 JSON result of a keychain call (packages/native/include/secret.h).
type secretResult struct {
	Status string `json:"status"`
	Value  string `json:"value"`
	Error  string `json:"error"`
}

func secretJSON(pointer *byte) (secretResult, error) {
	if pointer == nil {
		return secretResult{}, fmt.Errorf("secret native call returned null")
	}
	defer native.Free(unsafe.Pointer(pointer))
	var result secretResult
	if err := json.Unmarshal([]byte(native.GoString(pointer)), &result); err != nil {
		return secretResult{}, fmt.Errorf("invalid secret response: %w", err)
	}
	if result.Status == "error" {
		return secretResult{}, fmt.Errorf("%s", result.Error)
	}
	return result, nil
}

// SecretSet writes value as the keychain generic password of service and account, replacing an earlier value.
func (implementation) SecretSet(service, account string, value []byte) error {
	serviceText := native.CString(service)
	defer native.Free(unsafe.Pointer(serviceText))
	accountText := native.CString(account)
	defer native.Free(unsafe.Pointer(accountText))
	var bytes *uint8
	if len(value) > 0 {
		bytes = &value[0]
	}
	_, err := secretJSON(native.SpSecretSet(serviceText, accountText, bytes, uint64(len(value))))
	return err
}

// SecretGet returns the value of the keychain generic password of service and account. found is false when no item exists.
func (implementation) SecretGet(service, account string) (value []byte, found bool, err error) {
	serviceText := native.CString(service)
	defer native.Free(unsafe.Pointer(serviceText))
	accountText := native.CString(account)
	defer native.Free(unsafe.Pointer(accountText))
	result, err := secretJSON(native.SpSecretGet(serviceText, accountText))
	if err != nil {
		return nil, false, err
	}
	if result.Status == "absent" {
		return nil, false, nil
	}
	value, err = base64.StdEncoding.DecodeString(result.Value)
	if err != nil {
		return nil, false, fmt.Errorf("invalid secret value of account %s: %w", account, err)
	}
	return value, true, nil
}

// SecretDelete removes the keychain generic password of service and account. A missing item is not an error.
func (implementation) SecretDelete(service, account string) error {
	serviceText := native.CString(service)
	defer native.Free(unsafe.Pointer(serviceText))
	accountText := native.CString(account)
	defer native.Free(unsafe.Pointer(accountText))
	_, err := secretJSON(native.SpSecretDelete(serviceText, accountText))
	return err
}
