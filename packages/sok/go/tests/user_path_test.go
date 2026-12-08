package tests

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/sok/go/tests/platform"
)

// userPathRecord is the setup record of the user PATH registration in the user configuration folder that the platform gives for
// the environment; the platform tests check that folder.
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

// requireUserPath skips a test of the user PATH registration on an operating system that has none, with the reason of its
// platform (docs/spec/cli.md#user-path-registration).
func requireUserPath(t *testing.T) {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if reason := system.UserPath(); reason != nil {
		t.Skip(reason)
	}
}

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationInstallsOnceAndStaysDisabled(t *testing.T) {
	requireUserPath(t)
	home := newAgentHome(t).home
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

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationPreservesAnotherBundleAndReportsAConflict(t *testing.T) {
	requireUserPath(t)
	home := newAgentHome(t).home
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

// contract: cli.setup.user-path-registration
func TestUserPathEditsTheStartupFilesOfTheLoginShell(t *testing.T) {
	requireUserPath(t)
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
		home := newAgentHome(t).home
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
	home := newAgentHome(t).home
	executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
		filepath.Join(home, "Applications", "Test.app", "Contents", "MacOS", "sok"))
	paths := "/usr/bin:/bin"
	environment := sok.AgentEnvironment{Home: &home, Path: &paths}
	_, err := sok.ConfigureUserPath(environment, "/bin/tcsh", executable, nil)
	if want := "the login shell /bin/tcsh does not support soksak PATH registration"; err == nil || err.Error() != want {
		t.Fatalf("the login shell tcsh: %v, want %s", err, want)
	}
}

// contract: cli.setup.user-path-registration
func TestUserPathRegistrationRefusesAHomeOfAnotherUser(t *testing.T) {
	requireUserPath(t)
	parent := newAgentHome(t).home
	executable := copyExecutable(t, repositoryFile(t, "docs/spec/cases/setup/fixture.sh"),
		filepath.Join(parent, "Applications", "Test.app", "Contents", "MacOS", "sok"))
	home, err := testplatform.ForeignOwnerDirectory(parent)
	if err != nil {
		t.Fatal(err)
	}
	paths := "/usr/bin:/bin"
	environment := sok.AgentEnvironment{Home: &home, Path: &paths}
	_, err = sok.ConfigureUserPath(environment, "/bin/zsh", executable, nil)
	if want := home + ": the home belongs to another user than this process"; err == nil || err.Error() != want {
		t.Fatalf("the home of another user: %v, want %s", err, want)
	}
	if _, err := os.Lstat(filepath.Join(home, ".local")); !os.IsNotExist(err) {
		t.Fatalf("the refused registration created %s: %v", filepath.Join(home, ".local"), err)
	}
}
