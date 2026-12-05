package sok

import (
	"encoding/json"
	"errors"
	"reflect"
	"testing"
)

// The command word is the first positional argument; the value of a common option is no positional argument.
// contract: cli.command.command-word-skips-option-values
func TestTheCommandWordSkipsTheValuesOfCommonOptions(t *testing.T) {
	cases := []struct {
		args []string
		want string
	}{
		{[]string{"--window", "main", "core.tab.open", "--path", "a"}, "core.tab.open"},
		{[]string{"--window=main", "core.tab.open"}, "core.tab.open"},
		{[]string{"--verbose", "core.tab.open"}, "core.tab.open"},
		{[]string{"--config-dir", "/tmp/x"}, ""},
	}
	for _, c := range cases {
		if got := commandWord(c.args); got != c.want {
			t.Errorf("commandWord(%q) = %q, want %q", c.args, got, c.want)
		}
	}
}

// The arguments of a command are its name, the common options and the parameter flags with the values that follow them.
// contract: cli.command.arguments-separate-options-and-flags
func TestTheArgumentsOfACommandSeparateCommonOptionsFromParameterFlags(t *testing.T) {
	parsed, err := parseCommand([]string{"core.tab.open", "--window", "main", "--path", "a.txt", "--pinned", "--surface=left"})
	if err != nil {
		t.Fatal(err)
	}
	if parsed.name != "core.tab.open" {
		t.Fatalf("name = %q", parsed.name)
	}
	if want := map[string]string{"window": "main", "surface": "left"}; !reflect.DeepEqual(parsed.common, want) {
		t.Fatalf("common = %v, want %v", parsed.common, want)
	}
	if want := []string{"--path", "a.txt", "--pinned"}; !reflect.DeepEqual(parsed.flags, want) {
		t.Fatalf("flags = %q, want %q", parsed.flags, want)
	}
	for _, c := range []struct {
		args []string
		want string
	}{
		{[]string{"core.tab.open", "extra"}, "unexpected argument extra"},
		{[]string{"core.tab.open", "--window", "a", "--window=b"}, "--window is given twice"},
		{[]string{"core.tab.open", "--project"}, "--project needs a value"},
	} {
		_, err := parseCommand(c.args)
		var usageErr UsageError
		if !errors.As(err, &usageErr) || err.Error() != c.want {
			t.Errorf("parseCommand(%q) = %v, want the usage error %q", c.args, err, c.want)
		}
	}
}

func declared(t *testing.T, properties string) declaredCommand {
	t.Helper()
	var command declaredCommand
	if err := json.Unmarshal([]byte(`{"name":"probe.run","params":{"properties":`+properties+`}}`), &command); err != nil {
		t.Fatal(err)
	}
	return command
}

// The parameter flags are converted to the types of the schema: a boolean flag without a value is true, null is null when the
// type list holds it, and an enum keeps the declared value.
// contract: cli.command.flags-take-the-schema-types
func TestTheParameterFlagsAreConvertedToTheTypesOfTheSchema(t *testing.T) {
	command := declared(t, `{
		"path": {"type": "string"},
		"count": {"type": "integer"},
		"ratio": {"type": "number"},
		"pinned": {"type": "boolean"},
		"limit": {"type": ["integer", "null"]},
		"side": {"enum": ["left", "right", 3]},
		"rect": {"type": "object"},
		"ids": {"type": "array"}
	}`)
	params, err := parameters(command, []string{
		"--path", "a b", "--count=7", "--ratio", "1.5", "--pinned", "--limit", "null", "--side", "3",
		"--rect", `{"x":1}`, "--ids=[1,2]",
	})
	if err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(params)
	if err != nil {
		t.Fatal(err)
	}
	if want := `{"count":7,"ids":[1,2],"limit":null,"path":"a b","pinned":true,"ratio":1.5,"rect":{"x":1},"side":3}`; string(text) != want {
		t.Fatalf("parameters = %s, want %s", text, want)
	}
}

// A flag that the schema does not declare, a value of another type, a repeated flag and a flag without its value are usage
// errors that name the flag.
// contract: cli.command.flag-outside-the-schema-is-a-usage-error
func TestAParameterFlagThatDoesNotMatchTheSchemaIsAUsageError(t *testing.T) {
	command := declared(t, `{
		"path": {"type": "string"},
		"count": {"type": "integer"},
		"limit": {"type": ["integer", "boolean"]},
		"side": {"enum": ["left", "right"]}
	}`)
	cases := []struct {
		flags []string
		want  string
	}{
		{[]string{"--width", "3"}, "--width is not a parameter of probe.run; its parameters are count, limit, path, side"},
		{[]string{"--count", "seven"}, "--count must be integer"},
		{[]string{"--limit", "1.5"}, "--limit must be integer or boolean"},
		{[]string{"--side", "top"}, "--side must be one of left, right"},
		{[]string{"--path", "a", "--path", "b"}, "--path is given twice"},
		{[]string{"--path"}, "--path needs a value"},
		{[]string{"value"}, "unexpected argument value"},
	}
	for _, c := range cases {
		_, err := parameters(command, c.flags)
		var usageErr UsageError
		if !errors.As(err, &usageErr) || err.Error() != c.want {
			t.Errorf("parameters(%q) = %v, want the usage error %q", c.flags, err, c.want)
		}
	}
	if _, err := parameters(declared(t, `{"when": {"type": "date"}}`), []string{"--when", "today"}); err == nil ||
		err.Error() != "parameter --when has the unknown type date" {
		t.Fatalf("parameters with an unknown type = %v", err)
	}
}
