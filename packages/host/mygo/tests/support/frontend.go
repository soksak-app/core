package support

import (
	"testing/fstest"

	"golang.org/x/image/font/gofont/goregular"
)

// FixtureFrontend returns the fixture frontend of an application run: an empty core root, no view imports, an empty view start
// module and one bundled font, because the start of the application refuses a frontend without a bundled font
// (RegisterBundledFonts). The font is the Go Regular TrueType data of golang.org/x/image, so the test reads no file of another package.
func FixtureFrontend() fstest.MapFS {
	return fstest.MapFS{
		"frontend/core-root.json":                           {Data: []byte("[]")},
		"frontend/view-imports.json":                        {Data: []byte(`{"imports":{}}`)},
		"frontend/modules/@soksak/plugin-api/view-start.js": {Data: []byte("")},
		"frontend/fonts/GoRegular.ttf":                      {Data: goregular.TTF},
	}
}
