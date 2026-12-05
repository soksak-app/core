//go:build linux

package linux

// The callback tables of the Linux module follow the declaration of the native library: each entry of `SP_HOST_CALLBACKS` and
// `SP_HOST_DIAGNOSTIC_CALLBACKS` of host_callbacks.h, in its order, so the library calls each function through its own field.

import (
	"os"
	"reflect"
	"strings"
	"testing"
)

// declared returns the entry names of the list macro list of host_callbacks.h, in their order: each line
// `X(<mode>, <result>, <name>, ...)`.
func declared(t *testing.T, list string) []string {
	t.Helper()
	header, err := os.ReadFile("../../../../../native/include/host_callbacks.h")
	if err != nil {
		t.Fatal(err)
	}
	text := string(header)
	start := strings.Index(text, "#define "+list+"(X)")
	if start < 0 {
		t.Fatalf("host_callbacks.h declares no %s", list)
	}
	var names []string
	for _, line := range strings.Split(text[start:], "\n")[1:] {
		line = strings.TrimSpace(line)
		if !strings.HasPrefix(line, "X(") {
			break
		}
		fields := strings.Split(strings.TrimPrefix(line, "X("), ",")
		if len(fields) < 3 {
			t.Fatalf("entry without a name: %s", line)
		}
		names = append(names, strings.TrimSpace(fields[2]))
	}
	return names
}

func names(entries []callback) []string {
	result := make([]string, len(entries))
	for index, entry := range entries {
		result[index] = entry.name
	}
	return result
}

// contract: platform.native.callback-table-follows-the-header
func TestTheCallbackTableHasEachEntryOfTheHeaderInItsOrder(t *testing.T) {
	if got, want := names(callbacks), declared(t, "SP_HOST_CALLBACKS"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the callback table differs from SP_HOST_CALLBACKS of host_callbacks.h:\n got %v\nwant %v", got, want)
	}
	for _, entry := range callbacks {
		if reflect.TypeOf(entry.function).Kind() != reflect.Func {
			t.Fatalf("the entry %s holds no function", entry.name)
		}
	}
}
