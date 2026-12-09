//go:build unix

package unix

// The user PATH registration of macOS and Linux, a link in ~/.local/bin and a block in the startup files of the login shell
// (docs/spec/cli.md#user-path-registration). Both systems register alike, so the checks run on both.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
	// The layer of each Unix system registers itself in an init that builds only on that system.
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationInstallsOnceAndStaysDisabled(t *testing.T) {
	checkUserPathRegistrationInstallsOnceAndStaysDisabled(t)
}

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t *testing.T) {
	checkUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t)
}

// contract: cli.setup.user-path-registration
func TestUserPathEditsTheStartupFilesOfTheLoginShell(t *testing.T) {
	checkUserPathEditsTheStartupFilesOfTheLoginShell(t)
}

// newHome is a new home of the person for the check, in which the sok of the test process finds its folders.
func newHome(t *testing.T) string {
	t.Helper()
	home, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	support.SetSokEnvironment(t, home)
	t.Setenv("CLAUDE_CONFIG_DIR", "")
	os.Unsetenv("CLAUDE_CONFIG_DIR")
	return home
}

// userPathRecord is the setup record of the user PATH registration in the user configuration folder that the platform gives for
// the environment.
func userPathRecord(t *testing.T, environment sok.AgentEnvironment) string {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	folder, err := system.UserConfigFolder(*environment.Home, environment.Variables)
	if err != nil {
		t.Fatal(err)
	}
	return filepath.Join(folder, "app.soksak", "agent-setup.json")
}

// repositoryFile returns a file of the repository that holds this package, found by walking up from this source file.
func repositoryFile(t *testing.T, relative string) string {
	t.Helper()
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the support is unknown")
	}
	for dir := filepath.Dir(here); ; {
		candidate := filepath.Join(dir, relative)
		if _, err := os.Stat(candidate); err == nil {
			return candidate
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			t.Fatalf("no folder above %s holds %s", here, relative)
		}
		dir = parent
	}
}

// copyExecutable copies the file to path with mode 0755, creates its folder and returns the canonical path of the copy.
func copyExecutable(t *testing.T, source, path string) string {
	t.Helper()
	data, err := os.ReadFile(source)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o755); err != nil {
		t.Fatal(err)
	}
	canonical, err := filepath.EvalSymlinks(path)
	if err != nil {
		t.Fatal(err)
	}
	return canonical
}

// writeText writes the text to the file and creates its folder.
func writeText(t *testing.T, path, text string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
}

// fileText reads the file, or "" when it does not exist.
func fileText(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if os.IsNotExist(err) {
		return ""
	}
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// checkUserPathRegistrationInstallsOnceAndStaysDisabled checks the link and the startup block of a registration.
func checkUserPathRegistrationInstallsOnceAndStaysDisabled(t *testing.T) {
	home := newHome(t)
	profile := filepath.Join(home, ".zshrc")
	preexisting := "export EDITOR=vi\n"
	writeText(t, profile, preexisting)
	executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
		filepath.Join(home, "Applications", "soksak.app", "Contents", "MacOS", "sok"))
	paths := "/usr/bin"
	environment := sok.AgentEnvironment{Home: &home, Path: &paths}
	link := filepath.Join(home, ".local", "bin", "sok")
	record := userPathRecord(t, environment)

	if part, err := sok.UserPathState(environment); err != nil || part.Enabled == nil || !*part.Enabled || part.State != "missing" || part.Step != "" {
		t.Fatalf("state before registration: %+v, %v", part, err)
	}
	if _, err := os.Stat(record); !os.IsNotExist(err) {
		t.Fatalf("reading state created a record: %v", err)
	}
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || !changed {
		t.Fatalf("initial registration: changed=%v, %v", changed, err)
	}
	if target, err := filepath.EvalSymlinks(link); err != nil || target != executable {
		t.Fatalf("registered executable: %q, %v", target, err)
	}
	if content := fileText(t, profile); !strings.HasPrefix(content, preexisting) || strings.Count(content, "# >>> soksak PATH >>>") != 1 {
		t.Fatalf("startup profile: %q", content)
	}
	info, err := os.Stat(record)
	if err != nil {
		t.Fatal(err)
	}
	if got := info.Mode().Perm(); got != 0o600 {
		t.Fatalf("record mode: %o", got)
	}

	paths += string(os.PathListSeparator) + filepath.Dir(link)
	if part, err := sok.UserPathState(environment); err != nil || part.Enabled == nil || !*part.Enabled || part.State != "ok" {
		t.Fatalf("state after registration: %+v, %v", part, err)
	}
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || changed {
		t.Fatalf("repeated registration: changed=%v, %v", changed, err)
	}
	afterRepeat, err := os.Stat(record)
	if err != nil || !os.SameFile(info, afterRepeat) {
		t.Fatalf("repeated registration replaced its record: %v", err)
	}
	// The current shell still sees its startup block even if the public link is missing.
	if err := os.Remove(link); err != nil {
		t.Fatal(err)
	}
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || !changed {
		t.Fatalf("repair registration: changed=%v, %v", changed, err)
	}
	if content := fileText(t, profile); strings.Count(content, "# >>> soksak PATH >>>") != 1 {
		t.Fatalf("repair removed the startup block: %q", content)
	}

	enabled := false
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, &enabled); err != nil || !changed {
		t.Fatalf("disable registration: changed=%v, %v", changed, err)
	}
	if _, err := os.Lstat(link); !os.IsNotExist(err) {
		t.Fatalf("public link remains: %v", err)
	}
	if content := fileText(t, profile); content != preexisting {
		t.Fatalf("profile after disable: %q", content)
	}
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || changed {
		t.Fatalf("disabled startup: changed=%v, %v", changed, err)
	}
	if part, err := sok.UserPathState(environment); err != nil || part.Enabled == nil || *part.Enabled || part.State != "ok" {
		t.Fatalf("disabled state: %+v, %v", part, err)
	}
}

// checkUserPathRegistrationPreservesAnotherBundleAndReportsAConflict checks that a working sok on the PATH is kept and a
// file at the link is a conflict.
func checkUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t *testing.T) {
	home := newHome(t)
	fixture := repositoryFile(t, "docs/spec/cases/setup/fixture.sh")
	executable := copyExecutable(t, fixture, filepath.Join(home, "Applications", "first.app", "Contents", "MacOS", "sok"))
	other := copyExecutable(t, fixture, filepath.Join(home, "Applications", "second.app", "Contents", "MacOS", "sok"))
	paths := filepath.Dir(other)
	environment := sok.AgentEnvironment{Home: &home, Path: &paths}
	if changed, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err != nil || changed {
		t.Fatalf("existing bundle registration: changed=%v, %v", changed, err)
	}
	link := filepath.Join(home, ".local", "bin", "sok")
	if _, err := os.Lstat(link); !os.IsNotExist(err) {
		t.Fatalf("a local link was created: %v", err)
	}
	writeText(t, link, "mine\n")
	paths = "/usr/bin"
	if _, err := sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil); err == nil || !strings.Contains(err.Error(), link) {
		t.Fatalf("conflicting public file: %v", err)
	}
	if content := fileText(t, link); content != "mine\n" {
		t.Fatalf("conflicting public file changed: %q", content)
	}
}

// checkUserPathEditsTheStartupFilesOfTheLoginShell checks the startup files of each login shell.
func checkUserPathEditsTheStartupFilesOfTheLoginShell(t *testing.T) {
	const original = "# settings owned by the person\n"
	for _, test := range []struct {
		shell    string
		existing []string
		xdg      bool
		edited   []string
	}{
		{"/bin/bash", nil, false, []string{".bash_profile", ".bashrc"}},
		{"/bin/bash", []string{".profile"}, false, []string{".profile", ".bashrc"}},
		{"/bin/sh", nil, false, []string{".profile"}},
		{"/usr/bin/ksh", []string{".profile"}, false, []string{".profile"}},
		{"/usr/bin/fish", nil, true, []string{"xdg/fish/conf.d/soksak-path.fish"}},
	} {
		home := newHome(t)
		executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
			filepath.Join(home, "Applications", "Test.app", "Contents", "MacOS", "sok"))
		for _, name := range test.existing {
			writeText(t, filepath.Join(home, name), original)
		}
		paths := "/usr/bin:/bin"
		environment := sok.AgentEnvironment{Home: &home, Path: &paths, Variables: map[string]string{}}
		if test.xdg {
			environment.Variables["XDG_CONFIG_HOME"] = filepath.Join(home, "xdg")
		}
		if changed, err := sok.ConfigureUserPath(environment, test.shell, executable, nil); err != nil || !changed {
			t.Fatalf("%s: changed=%v, %v", test.shell, changed, err)
		}
		edited := []string{}
		for _, name := range test.edited {
			file := filepath.Join(home, name)
			edited = append(edited, file)
			if content := fileText(t, file); strings.Count(content, "# >>> soksak PATH >>>") != 1 {
				t.Fatalf("%s %s: %q", test.shell, file, content)
			}
		}
		var record struct {
			Path struct {
				Profiles []string `json:"profiles"`
			} `json:"path"`
		}
		if err := json.Unmarshal([]byte(fileText(t, userPathRecord(t, environment))), &record); err != nil {
			t.Fatal(err)
		}
		if !slices.Equal(record.Path.Profiles, edited) {
			t.Fatalf("%s: the record owns %q, not %q", test.shell, record.Path.Profiles, edited)
		}
		disabled := false
		if changed, err := sok.ConfigureUserPath(environment, test.shell, executable, &disabled); err != nil || !changed {
			t.Fatalf("%s: disable changed=%v, %v", test.shell, changed, err)
		}
		for i, name := range test.edited {
			if slices.Contains(test.existing, name) {
				if content := fileText(t, edited[i]); content != original {
					t.Fatalf("%s %s after disable: %q", test.shell, edited[i], content)
				}
			} else if _, err := os.Lstat(edited[i]); !os.IsNotExist(err) {
				t.Fatalf("%s %s remains: %v", test.shell, edited[i], err)
			}
		}
	}
	home := newHome(t)
	executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
		filepath.Join(home, "Applications", "Test.app", "Contents", "MacOS", "sok"))
	paths := "/usr/bin:/bin"
	environment := sok.AgentEnvironment{Home: &home, Path: &paths}
	_, err := sok.ConfigureUserPath(environment, "/bin/tcsh", executable, nil)
	if want := "the login shell /bin/tcsh does not support soksak PATH registration"; err == nil || err.Error() != want {
		t.Fatalf("the login shell tcsh: %v, want %s", err, want)
	}
}
