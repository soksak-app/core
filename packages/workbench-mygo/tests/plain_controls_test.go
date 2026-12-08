package workbench_test

import (
	"encoding/json"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"path/filepath"
	"testing"
)

// The controls of the workbench are the Text and Select parts of the settings (docs/spec/settings.md#controls), so the declaration holds
// no look of a control that the page takes from its browser, and the workbench draws no such control.
func TestTheWorkbenchHasNoPlainControls(t *testing.T) {
	data, err := os.ReadFile("../src/workbench.json")
	if err != nil {
		t.Fatal(err)
	}
	var declaration map[string]json.RawMessage
	if err := json.Unmarshal(data, &declaration); err != nil {
		t.Fatal(err)
	}
	if _, ok := declaration["plainControls"]; ok {
		t.Error("workbench.json declares plainControls")
	}
	paths, err := filepath.Glob("../src/*.go")
	if err != nil {
		t.Fatal(err)
	}
	for _, path := range paths {
		file, err := parser.ParseFile(token.NewFileSet(), path, nil, 0)
		if err != nil {
			t.Fatal(err)
		}
		ast.Inspect(file, func(node ast.Node) bool {
			if spec, ok := node.(*ast.TypeSpec); ok && spec.Name.Name == "PlainControls" {
				t.Errorf("%s declares PlainControls", path)
			}
			return true
		})
	}
}
