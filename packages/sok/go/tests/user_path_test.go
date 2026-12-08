package tests

import (
	"os"
	"path/filepath"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	testplatform "github.com/soksak-app/core/packages/sok/go/tests/platform"
)

// contract: cli.setup.user-path-refuses-a-home-of-another-user
func TestUserPathRegistrationRefusesAHomeOfAnotherUser(t *testing.T) {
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
