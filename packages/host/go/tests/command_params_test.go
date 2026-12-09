package host_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// TestTheHostRefusesTheParamsOfEachCase runs each case of docs/spec/cases/command-params.json and command-param-ranges.json through the check that the endpoint
// of the host and the registry of the mygo workbench refuse a command with.
// contract: exposure.command-params.checked-before-the-run
func TestTheHostRefusesTheParamsOfEachCase(t *testing.T) {
	type commandCase struct {
		Name, Command string
		Schema        any
		Params        json.RawMessage
		Error         *string
	}
	var cases []commandCase
	for _, name := range []string{"command-params.json", "command-param-ranges.json"} {
		text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "docs", "spec", "cases", name))
		if err != nil {
			t.Fatal(err)
		}
		var file struct{ Cases []commandCase }
		if err := json.Unmarshal(text, &file); err != nil {
			t.Fatal(err)
		}
		cases = append(cases, file.Cases...)
	}
	if len(cases) < 8 {
		t.Fatalf("command-params.json and command-param-ranges.json hold %d cases, fewer than eight", len(cases))
	}
	for _, c := range cases {
		want := ""
		if c.Error != nil {
			want = *c.Error
		}
		if got := host.CommandParamsRefusal(c.Command, c.Schema, c.Params); got != want {
			t.Errorf("%s: refused with %q, want %q", c.Name, got, want)
		}
	}
}
