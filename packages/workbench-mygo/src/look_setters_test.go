package workbench

import (
	"os"
	"regexp"
	"strings"
	"testing"
)

// lookSetter matches a call that sets the drawn look of an element. A page file draws its objects through the components of its
// component file (components_*.go), so it sets no look itself. context.Background() is a Go context and not a look, so the check
// skips that call.
var lookSetter = regexp.MustCompile(`\.(Background|Border|Radius|TextColor|FontSize|FontWeight|PlaceholderColor)\(`)

// contextBackground is the Go context call that shares its name with the look setter Background.
const contextBackground = "context.Background()"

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
	"host_calls.go",
}

func TestPageFilesSetNoLookOfTheirOwn(t *testing.T) {
	for _, name := range pageLookFiles {
		t.Run(name, func(t *testing.T) {
			src, err := os.ReadFile(name)
			if err != nil {
				t.Fatal(err)
			}
			for i, line := range strings.Split(string(src), "\n") {
				if lookSetter.MatchString(strings.ReplaceAll(line, contextBackground, "")) && !strings.HasPrefix(strings.TrimSpace(line), "//") {
					t.Errorf("%s:%d sets a look outside its component: %s", name, i+1, strings.TrimSpace(line))
				}
			}
		})
	}
}
