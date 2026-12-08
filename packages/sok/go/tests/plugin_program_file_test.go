package tests

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// installProgramProbe packages a view plugin whose programs.run names a program file in bin and installs it. With written, the
// release holds the program file tool that support.ProgramFile writes, executable or not for this system, and programs.run names
// that file; without it, the release holds no program file and programs.run names plugin:bin/tool. It returns the exit code, the
// standard error, whether the installation state was written, and the configuration folder.
func installProgramProbe(t *testing.T, written, executable bool) (int, string, bool, string) {
	t.Helper()
	dir := t.TempDir()
	program := "bin/tool"
	var files []string
	if written {
		if err := os.MkdirAll(filepath.Join(dir, "bin"), 0o755); err != nil {
			t.Fatal(err)
		}
		path, err := support.ProgramFile(filepath.Join(dir, "bin"), "tool", executable)
		if err != nil {
			t.Fatal(err)
		}
		program = "bin/" + filepath.Base(path)
		files = []string{program}
	}
	manifest := map[string]any{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.",
		"surface": map[string]any{"composition": map[string]any{"kind": "view", "page": "ui/page.html"}},
		"mark":    "P", "icon": "<svg></svg>",
		"programs": map[string]any{"run": map[string]any{"program": "plugin:" + program}}}
	support.WriteTree(t, dir, map[string]string{
		"package.json": jsonText(t, map[string]any{"name": "@scope/plugin-probe", "version": "0.2.0",
			"engines": map[string]any{"soksak": "^0.0.2"}, "files": append([]string{"plugin.json", "ui/page.html"}, files...)}),
		"plugin.json":  jsonText(t, manifest),
		"ui/page.html": "",
	})
	release := support.PackRelease(t, dir, t.TempDir())
	config := t.TempDir()
	support.RunJSON(t, "registry", "use", indexForRelease(t, release["release"], release["sha256"]), "--config-dir", config)
	code, _, stderr := run("plugin", "install", "probe", "--config-dir", config)
	return code, stderr, exists(filepath.Join(config, "plugins", "installed.json")), config
}

// contract: install.plugin-program-file
func TestPluginInstallChecksTheProgramFileOfThePlugin(t *testing.T) {
	code, stderr, installed, _ := installProgramProbe(t, true, true)
	if code != 0 || !installed {
		t.Fatalf("an executable program file: code %d stderr %q installed %v", code, stderr, installed)
	}
	code, stderr, installed, _ = installProgramProbe(t, true, false)
	want := "sok: plugin probe: programs.run program plugin:bin/tool is not a regular executable file\n"
	if code != 1 || stderr != want || installed {
		t.Fatalf("a program file without an execute bit: code %d stderr %q installed %v, want %q", code, stderr, installed, want)
	}
	code, stderr, installed, _ = installProgramProbe(t, false, true)
	want = "sok: plugin probe: programs.run program plugin:bin/tool is not found\n"
	if code != 1 || stderr != want || installed {
		t.Fatalf("a missing program file: code %d stderr %q installed %v, want %q", code, stderr, installed, want)
	}
}

// A refused installation removes the version folder that it extracted, so the next installation of the same version extracts the
// release again instead of reading the refused files (docs/spec/installation.md#installation-layout).
// contract: install.refused-install-leaves-no-version-folder
func TestARefusedPluginInstallLeavesNoVersionFolder(t *testing.T) {
	code, stderr, installed, config := installProgramProbe(t, true, false)
	if code != 1 || installed {
		t.Fatalf("a program file without an execute bit: code %d stderr %q installed %v", code, stderr, installed)
	}
	if folder := filepath.Join(config, "plugins", "probe", "0.2.0"); exists(folder) {
		t.Fatalf("the refused installation left %s", folder)
	}
}
