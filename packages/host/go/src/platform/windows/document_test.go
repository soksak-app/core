//go:build windows

package windows

import "testing"

// contract: platform.windows.core-root.stored-once
func TestTheCoreRootResolverIsStoredOnceAndTheImportMapIsKept(t *testing.T) {
	resolve := func(string, string) ([]byte, string, bool) { return nil, "", false }
	if err := (implementation{}).SetCoreRoot(resolve); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetCoreRoot(resolve); err == nil || err.Error() != "the core root resolver is already set" {
		t.Fatalf("second resolver: %v", err)
	}
	for _, text := range []string{`{"imports":{}}`, `{"imports":{"soksak":"soksak://core/soksak.js"}}`} {
		if err := (implementation{}).SetViewImportMap(text); err != nil {
			t.Fatal(err)
		}
	}
	coreRoot.Lock()
	defer coreRoot.Unlock()
	if _, _, found := coreRoot.resolve("plugin", "/a.js"); found {
		t.Fatal("the stored resolver is not the one that was set")
	}
	if coreRoot.importMap == nil || *coreRoot.importMap != `{"imports":{"soksak":"soksak://core/soksak.js"}}` {
		t.Fatalf("import map %v", coreRoot.importMap)
	}
}
