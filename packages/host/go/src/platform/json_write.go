package platform

import (
	"encoding"
	"encoding/json"
	"fmt"
	"math"
	"reflect"
	"sort"
	"strconv"
	"strings"
)

// The JSON writer of the host for values that JSON may not carry (docs/spec/hosts.md#rules): encoding/json refuses NaN, Infinity
// and -Infinity without the path of the number, so WriteJSON first looks for the first such number and refuses it with its path.
// A write never panics on a refusal; the caller returns the refusal as the error of its operation.

var (
	jsonMarshaler = reflect.TypeOf((*json.Marshaler)(nil)).Elem()
	textMarshaler = reflect.TypeOf((*encoding.TextMarshaler)(nil)).Elem()
	jsonNumber    = reflect.TypeOf(json.Number(""))
)

// jsonDepth bounds the walk; encoding/json refuses a cycle deeper than it with its own error.
const jsonDepth = 1000

// JSONRefusal returns the reason that JSON cannot carry value, or nil when it can. The reason names the path of the first number
// of value that is NaN, Infinity or -Infinity from the root of value, as `a.b[2]` with the JSON names of struct fields, or `the
// value` for the root itself. A value whose type writes its own JSON or text is left to that method.
func JSONRefusal(value any) error {
	return jsonRefusalAt(reflect.ValueOf(value), "", 0)
}

// WriteJSON returns the JSON text of value, or the refusal of a value that JSON cannot carry, with its path when JSONRefusal names
// it and otherwise with the error of encoding/json.
func WriteJSON(value any) ([]byte, error) {
	if err := JSONRefusal(value); err != nil {
		return nil, err
	}
	return json.Marshal(value)
}

func jsonRefusalAt(v reflect.Value, path string, depth int) error {
	if !v.IsValid() || depth > jsonDepth {
		return nil
	}
	named := path
	if named == "" {
		named = "the value"
	}
	if v.Type() == jsonNumber {
		number, err := strconv.ParseFloat(v.String(), 64)
		if err == nil && !math.IsNaN(number) && !math.IsInf(number, 0) {
			return nil
		}
		return fmt.Errorf("%s is the number text %q, which JSON cannot carry", named, v.String())
	}
	if v.Kind() != reflect.Interface && v.Kind() != reflect.Pointer &&
		(v.Type().Implements(jsonMarshaler) || v.Type().Implements(textMarshaler) ||
			reflect.PointerTo(v.Type()).Implements(jsonMarshaler) || reflect.PointerTo(v.Type()).Implements(textMarshaler)) {
		return nil
	}
	switch v.Kind() {
	case reflect.Float32, reflect.Float64:
		number := v.Float()
		switch {
		case math.IsNaN(number):
			return fmt.Errorf("%s is NaN, which JSON cannot carry", named)
		case math.IsInf(number, 1):
			return fmt.Errorf("%s is Infinity, which JSON cannot carry", named)
		case math.IsInf(number, -1):
			return fmt.Errorf("%s is -Infinity, which JSON cannot carry", named)
		}
	case reflect.Pointer, reflect.Interface:
		if !v.IsNil() {
			return jsonRefusalAt(v.Elem(), path, depth+1)
		}
	case reflect.Slice, reflect.Array:
		// Bytes, json.RawMessage among them, hold no number of the value.
		if v.Type().Elem().Kind() == reflect.Uint8 {
			return nil
		}
		for index := 0; index < v.Len(); index++ {
			if err := jsonRefusalAt(v.Index(index), fmt.Sprintf("%s[%d]", path, index), depth+1); err != nil {
				return err
			}
		}
	case reflect.Map:
		// The keys are read in the order of their text, so the first refused path is the same at each write.
		keys := v.MapKeys()
		sort.Slice(keys, func(a, b int) bool { return fmt.Sprint(keys[a]) < fmt.Sprint(keys[b]) })
		for _, key := range keys {
			if err := jsonRefusalAt(v.MapIndex(key), jsonChild(path, fmt.Sprint(key)), depth+1); err != nil {
				return err
			}
		}
	case reflect.Struct:
		for index := 0; index < v.NumField(); index++ {
			field := v.Type().Field(index)
			tag := field.Tag.Get("json")
			// silent: a tag without a comma is the name alone, and the options after the comma name no member.
			name, _, _ := strings.Cut(tag, ",")
			if tag == "-" || (!field.IsExported() && !field.Anonymous) {
				continue
			}
			child := jsonChild(path, name)
			switch {
			case field.Anonymous && name == "":
				// The fields of an embedded struct without a name are fields of the outer object.
				child = path
			case name == "":
				child = jsonChild(path, field.Name)
			}
			if err := jsonRefusalAt(v.Field(index), child, depth+1); err != nil {
				return err
			}
		}
	}
	return nil
}

func jsonChild(path, name string) string {
	if path == "" {
		return name
	}
	return path + "." + name
}
