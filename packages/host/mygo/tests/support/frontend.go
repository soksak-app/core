package support

import (
	"errors"
	"os"
	"path/filepath"
	"runtime"
	"testing/fstest"
)

// FixtureFrontend returns the fixture frontend of an application run: an empty core root, no view imports, an empty view start
// module and the bundled font of the workbench (packages/workbench/fonts), because the start of the application refuses a frontend
// without a bundled font (RegisterBundledFonts).
func FixtureFrontend() (fstest.MapFS, error) {
	// The font is found from this file: support, tests, mygo, host, packages and the repository root.
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		return nil, errors.New("the source file of the support package is unknown")
	}
	font, err := os.ReadFile(filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "workbench", "fonts", "JetBrainsMono-Regular.ttf"))
	if err != nil {
		return nil, err
	}
	return fstest.MapFS{
		"frontend/core-root.json":                           {Data: []byte("[]")},
		"frontend/view-imports.json":                        {Data: []byte(`{"imports":{}}`)},
		"frontend/modules/@soksak/plugin-api/view-start.js": {Data: []byte("")},
		"frontend/fonts/JetBrainsMono-Regular.ttf":          {Data: font},
	}, nil
}
