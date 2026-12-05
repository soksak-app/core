package tests

// Replays every case of the registry index member table (docs/spec/cases/registry-index-members.json) through
// `sok registry use`.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src"
)

// memberCases is the registry index member table of docs/spec/cases, which no package owns.
type memberCases struct {
	Cases []struct {
		ID    string          `json:"id"`
		Index json.RawMessage `json:"index"`
		Error *string         `json:"error"`
	} `json:"cases"`
}

func readMemberCases(t *testing.T) memberCases {
	t.Helper()
	_, here, _, _ := runtime.Caller(0)
	data, err := os.ReadFile(filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "docs", "spec", "cases", "registry-index-members.json"))
	if err != nil {
		t.Fatal(err)
	}
	var table memberCases
	if err := json.Unmarshal(data, &table); err != nil {
		t.Fatal(err)
	}
	if len(table.Cases) == 0 {
		t.Fatal("the registry index member case table holds no case")
	}
	return table
}

// contract: install.registry.index-required-members
func TestRegistryUseReadsTheRegistryIndexMemberCaseTable(t *testing.T) {
	for _, c := range readMemberCases(t).Cases {
		dir := t.TempDir()
		path := filepath.Join(dir, "index.json")
		if err := os.WriteFile(path, c.Index, 0o644); err != nil {
			t.Fatal(err)
		}
		_, err := sok.UseRegistry(dir, path, sok.DefaultFetcher)
		_, stat := os.Stat(filepath.Join(dir, "plugins", "registry.json"))
		written := stat == nil
		switch {
		case c.Error == nil && err == nil && written:
		case c.Error != nil && err != nil && err.Error() == path+": "+*c.Error && !written:
		default:
			want := "accepted"
			if c.Error != nil {
				want = *c.Error
			}
			t.Errorf("case %s: %v, plugins/registry.json written %v, want %s", c.ID, err, written, want)
		}
	}
}
