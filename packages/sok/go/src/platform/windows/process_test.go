//go:build windows

package windows

import (
	"strings"
	"testing"
	"unicode/utf16"
)

// contract: platform.windows.file-mode.program-extensions
func TestAProgramHasAnExtensionOfPathext(t *testing.T) {
	const extensions = ".COM;.EXE;.BAT;.CMD;.PS1"
	for _, program := range []string{"tool.exe", "tool.EXE", "run.cmd", "x.Ps1"} {
		if !programExtension(program, extensions) {
			t.Fatalf("%s is no program", program)
		}
	}
	for _, other := range []string{"tool", "tool.sh", "notes.txt", "tool.exe.txt"} {
		if programExtension(other, extensions) {
			t.Fatalf("%s is a program", other)
		}
	}
	if !programExtension("tool.bat", "") || programExtension("tool.ps1", "") {
		t.Fatal("the default list is not .COM;.EXE;.BAT;.CMD")
	}
}

// contract: platform.windows.file-mode.program-extensions
func TestAPathextThatIsNoUnicodeTextIsAnError(t *testing.T) {
	if got, err := programExtensionsOf(utf16.Encode([]rune(".EXE;.CMD"))); err != nil || got != ".EXE;.CMD" {
		t.Fatalf("extensions %q, %v, want .EXE;.CMD", got, err)
	}
	if got, err := programExtensionsOf(nil); err != nil || got != "" {
		t.Fatalf("extensions %q, %v of an empty value, want none", got, err)
	}
	if _, err := programExtensionsOf([]uint16{'.', 0xD800}); err == nil || !strings.HasPrefix(err.Error(), "PATHEXT holds no Unicode text") {
		t.Fatalf("error %v, want that PATHEXT holds no Unicode text", err)
	}
}
