package workbench

import (
	"os"
	"regexp"
	"strings"
	"testing"
)

// lookSetter matches a call that sets the drawn look of an element. A page file draws its objects through the components of its
// component file (components_*.go), so it sets no look itself.
var lookSetter = regexp.MustCompile(`\.(Background|Border|Radius|TextColor|FontSize|FontWeight|PlaceholderColor)\(`)

// pageLookFiles are the non-component files that the check covers. A file joins this list in the change that moves its look into
// a component, so it passes only when the file sets no look of its own.
var pageLookFiles = []string{
	"home_page.go",
	"sidebar_screen.go",
	"notice_center_draw.go",
	"settings_draw.go",
	"debug_screen.go",
	"chrome.go",
	"plain_controls.go",
	"sidebar_missing.go",
}

func TestPageFilesSetNoLookOfTheirOwn(t *testing.T) {
	for _, name := range pageLookFiles {
		t.Run(name, func(t *testing.T) {
			src, err := os.ReadFile(name)
			if err != nil {
				t.Fatal(err)
			}
			for i, line := range strings.Split(string(src), "\n") {
				if lookSetter.MatchString(line) && !strings.HasPrefix(strings.TrimSpace(line), "//") {
					t.Errorf("%s:%d sets a look outside its component: %s", name, i+1, strings.TrimSpace(line))
				}
			}
		})
	}
}
