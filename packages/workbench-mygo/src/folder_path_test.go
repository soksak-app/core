package workbench

import "testing"

// A folder path keeps the form that the host wrote it in, whatever system runs the workbench (docs/spec/hosts.md#absolute-paths): a
// POSIX path joins and splits at /, and a Windows path joins with its own separator and splits at either.
func TestAFolderPathKeepsTheFormOfItsSystem(t *testing.T) {
	for _, item := range []struct{ folder, name, joined string }{
		{"/chosen", "widget", "/chosen/widget"},
		{"/chosen/", "widget", "/chosen/widget"},
		{"/", "widget", "/widget"},
		{"~/Work", "alpha", "~/Work/alpha"},
		{`C:\chosen`, "widget", `C:\chosen\widget`},
		{`C:\chosen\`, "widget", `C:\chosen\widget`},
		{`C:\`, "widget", `C:\widget`},
		{"C:/chosen", "widget", "C:/chosen/widget"},
		{`\\server\share`, "widget", `\\server\share\widget`},
		{`C:\Users\a b`, "tool.kit", `C:\Users\a b\tool.kit`},
	} {
		if got := joinFolder(item.folder, item.name); got != item.joined {
			t.Errorf("joinFolder(%q, %q) = %q, want %q", item.folder, item.name, got, item.joined)
		}
	}
	for _, item := range []struct{ path, folder, name string }{
		{"/work/beta", "/work", "beta"},
		{"/work/beta/", "/work", "beta"},
		{"/beta", "/", "beta"},
		{"~/Work/alpha", "~/Work", "alpha"},
		{"~/alpha", "~/", "alpha"},
		{`C:\work\beta`, `C:\work`, "beta"},
		{`C:\beta`, `C:\`, "beta"},
		{"C:/work/beta", "C:/work", "beta"},
		{`C:\work/beta`, `C:\work`, "beta"},
		{`\\server\share\beta`, `\\server\share\`, "beta"},
		{`\\server\share\a\beta`, `\\server\share\a`, "beta"},
		// A \ in a POSIX path is part of its name.
		{`/work/a\b`, "/work", `a\b`},
		{"/", "/", ""},
		{`C:\`, `C:\`, ""},
	} {
		if folder, name := splitFolder(item.path); folder != item.folder || name != item.name {
			t.Errorf("splitFolder(%q) = %q, %q, want %q, %q", item.path, folder, name, item.folder, item.name)
		}
	}
	for root, title := range map[string]string{"/work/alpha": "alpha", `C:\work\alpha`: "alpha", "C:/work/alpha": "alpha", "/": "/", `C:\`: `C:\`} {
		if got := baseName(root); got != title {
			t.Errorf("baseName(%q) = %q, want %q", root, got, title)
		}
	}
}
