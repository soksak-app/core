//go:build darwin

package darwin

// The callback tables of the darwin module follow the declaration of the native library: each entry of `SP_HOST_CALLBACKS` and
// `SP_HOST_DIAGNOSTIC_CALLBACKS` of host_callbacks.h, in its order, so the binding of the framework adapter gives the library
// each function through its own field.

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

// fields returns the entries of a callback table, the fields of table in their order, each named as its entry of the header:
// the field NativeUiRun is the entry native_ui_run. Every field holds a function.
func fields(t *testing.T, table any) []string {
	t.Helper()
	value := reflect.ValueOf(table)
	var names []string
	for index := range value.NumField() {
		field := value.Type().Field(index)
		if field.Type.Kind() != reflect.Func || value.Field(index).IsNil() {
			t.Fatalf("the entry %s holds no function", field.Name)
		}
		var name strings.Builder
		for at, letter := range field.Name {
			if at > 0 && letter >= 'A' && letter <= 'Z' {
				name.WriteByte('_')
			}
			name.WriteString(strings.ToLower(string(letter)))
		}
		names = append(names, name.String())
	}
	return names
}

// contract: platform.native.callback-table-follows-the-header
func TestTheCallbackTableHasEachEntryOfTheHeaderInItsOrder(t *testing.T) {
	if got, want := fields(t, callbackHandlers()), declared(t, "SP_HOST_CALLBACKS"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the callback table differs from SP_HOST_CALLBACKS of host_callbacks.h:\n got %v\nwant %v", got, want)
	}
}
