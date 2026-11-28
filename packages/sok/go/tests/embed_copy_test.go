package tests

import (
	"bytes"
	"os"
	"path/filepath"
	"runtime"
	"testing"
)

// The Go module embeds three declarations as copies that are tracked in packages/sok/go/src, because go:embed reads only files inside
// the module, so a checkout builds without a copy step. Each copy must hold the bytes of its source (Makefile copy-sok-json).
// contract: sok.embedded-copies.are-the-sources
func TestTheEmbeddedCopiesOfTheGoModuleAreTheirSources(t *testing.T) {
	_, here, _, _ := runtime.Caller(0)
	root := filepath.Join(filepath.Dir(here), "..", "..", "..", "..")
	for _, pair := range [][2]string{
		{"packages/workbench/workbench.json", "packages/sok/go/src/workbench.json"},
		{"packages/workbench/shortcuts.json", "packages/sok/go/src/shortcuts.json"},
		{"docs/spec/cases/plugin-categories.json", "packages/sok/go/src/plugin-categories.json"},
	} {
		source, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(pair[0])))
		if err != nil {
			t.Fatal(err)
		}
		copied, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(pair[1])))
		if err != nil {
			t.Fatalf("the embedded copy %s is missing from the checkout: %v", pair[1], err)
		}
		if !bytes.Equal(source, copied) {
			t.Fatalf("%s differs from %s; run make copy-sok-json and commit the copy", pair[1], pair[0])
		}
	}
}
