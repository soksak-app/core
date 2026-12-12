package host

// The account runs and account homes of a plugin (docs/spec/native-surfaces.md#account-runs).

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// accountDeclarations are the programs of a plugin whose account programs take the kind and the home.
func accountDeclarations(t *testing.T) map[string]programDeclaration {
	t.Helper()
	declared, err := parseProgramDeclarations(json.RawMessage(`{
		"account-status": {"program": "plugin:bin/account.mjs", "args": [{"pattern": "[a-z][a-z0-9-]*"}, {"pattern": "/.+"}]},
		"account-node": {"program": "node", "args": [{"pattern": "[a-z][a-z0-9-]*"}, {"pattern": "/.+"}]},
		"account-path": {"program": "bin/account", "args": [{"pattern": "[a-z][a-z0-9-]*"}, {"pattern": "/.+"}]}
	}`))
	if err != nil {
		t.Fatal(err)
	}
	return declared
}

// contract: account.run.working-folder-is-the-plugin-data-folder
// An account run starts in the data folder of the plugin with the arguments that its pattern slots accept, and needs no project.
func TestAnAccountRunStartsInThePluginDataFolder(t *testing.T) {
	declared := accountDeclarations(t)
	for _, name := range []string{"account-status", "account-node"} {
		run, err := checkAccountRun(declared, "plugin-x", name, []string{"claude", "/data/plugin-x/accounts/account-1"}, "/data/plugin-x")
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if run.Directory != "/data/plugin-x" || !slices.Equal(run.Args, []string{"claude", "/data/plugin-x/accounts/account-1"}) {
			t.Fatalf("%s: run %+v", name, run)
		}
	}
	if _, err := checkAccountRun(declared, "plugin-x", "account-node", []string{"Claude", "/h"}, "/data/plugin-x"); err == nil ||
		err.Error() != "program account-node argument 1 Claude does not match its pattern" {
		t.Fatalf("an argument outside its pattern answered %v", err)
	}
	if _, err := checkAccountRun(declared, "plugin-x", "login", []string{"a", "/h"}, "/data/plugin-x"); err == nil ||
		err.Error() != "program login is not declared by plugin-x" {
		t.Fatalf("an undeclared name answered %v", err)
	}
}

// contract: account.run.refuses-a-path-program
func TestAnAccountRunRefusesAProgramPath(t *testing.T) {
	_, err := checkAccountRun(accountDeclarations(t), "plugin-x", "account-path", []string{"claude", "/h"}, "/data/plugin-x")
	if err == nil || err.Error() != "program account-path must be a plugin path or a bare name in an account run" {
		t.Fatalf("error %v", err)
	}
}

// contract: account.run.refuses-fifth-open-run
func TestTheFifthOpenAccountRunOfAPluginIsRefused(t *testing.T) {
	var runs programRuns
	cancel := func(error) {}
	if err := runs.begin("s1", 1, cancel); err != nil {
		t.Fatal(err)
	}
	for run := uint64(1); run <= programRunsPerSurface; run++ {
		if err := runs.beginAccount("plugin-x", run, cancel); err != nil {
			t.Fatalf("run %d refused: %v", run, err)
		}
	}
	if err := runs.beginAccount("plugin-x", 5, cancel); err == nil || err.Error() != "program run: 4 runs are open on plugin plugin-x" {
		t.Fatalf("error %v", err)
	}
	if err := runs.beginAccount("plugin-y", 1, cancel); err != nil {
		t.Fatalf("another plugin was refused: %v", err)
	}
}

// contract: account.run.refuses-an-open-run-identifier
func TestAnAccountRunOfAnOpenIdentifierIsRefused(t *testing.T) {
	var runs programRuns
	cancel := func(error) {}
	if err := runs.beginAccount("plugin-x", 3, cancel); err != nil {
		t.Fatal(err)
	}
	if err := runs.beginAccount("plugin-x", 3, cancel); err == nil || err.Error() != "program run: run 3 is already open on plugin plugin-x" {
		t.Fatalf("error %v", err)
	}
	if err := runs.begin("plugin-x", 3, cancel); err != nil {
		t.Fatalf("a surface of the same name is another owner: %v", err)
	}
}

// contract: account.run.cancel-is-idempotent
func TestAnAccountRunCancelIsIdempotent(t *testing.T) {
	var runs programRuns
	ctx, cancel := context.WithCancelCause(context.Background())
	if err := runs.beginAccount("plugin-x", 1, cancel); err != nil {
		t.Fatal(err)
	}
	runs.cancel("plugin-x", 1)
	if ctx.Err() != nil {
		t.Fatal("the cancel of a surface run ended an account run")
	}
	runs.cancelAccount("plugin-x", 1)
	runs.cancelAccount("plugin-x", 1)
	runs.cancelAccount("plugin-x", 9)
	if context.Cause(ctx) != ProgramCancelled {
		t.Fatalf("cause %v", context.Cause(ctx))
	}
}

// contract: account.run.window-close-ends-the-run
func TestTheWindowEndsAnAccountRunAndASurfaceEndsNone(t *testing.T) {
	var runs programRuns
	ctx, cancel := context.WithCancelCause(context.Background())
	if err := runs.beginAccount("plugin-x", 1, cancel); err != nil {
		t.Fatal(err)
	}
	runs.end("plugin-x", ProgramSurfaceClosed)
	if ctx.Err() != nil {
		t.Fatal("the end of a surface ended an account run")
	}
	runs.endAll(ProgramWindowClosed)
	if context.Cause(ctx) != ProgramWindowClosed {
		t.Fatalf("cause %v", context.Cause(ctx))
	}
}

// accountKindOf reads the kind file of home.
func accountKindOf(t *testing.T, home string) string {
	t.Helper()
	data, err := os.ReadFile(filepath.Join(home, ".soksak-account.json"))
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// modeOf answers the permission bits of path.
func modeOf(t *testing.T, path string) os.FileMode {
	t.Helper()
	info, err := os.Lstat(path)
	if err != nil {
		t.Fatal(err)
	}
	return info.Mode().Perm()
}

// contract: account.home.is-one-folder-for-every-application
// Two applications with their own configuration directories name the same home of an account, so a login that one of them makes
// in the home is the login of the other, and an add of the same account in the other application keeps it.
func TestTwoApplicationsNameOneHomeOfAnAccount(t *testing.T) {
	root := filepath.Join(t.TempDir(), "accounts")
	first, second := t.TempDir(), t.TempDir()
	records := []AccountRecord{{ID: "work", Kind: "claude"}}
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatal(err)
	}
	homes, err := AccountHomes(root, first, "agents", records)
	if err != nil {
		t.Fatal(err)
	}
	if homes.Folder != filepath.Join(root, "agents") {
		t.Fatalf("the folder of the homes is %q", homes.Folder)
	}
	if err := os.WriteFile(filepath.Join(homes.Folder, "work", "login.json"), []byte("login"), 0o600); err != nil {
		t.Fatal(err)
	}
	other, err := AccountHomes(root, second, "agents", records)
	if err != nil || other.Folder != homes.Folder {
		t.Fatalf("the other application names %+v, %v; want %q", other, err, homes.Folder)
	}
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatalf("the add of the other application answered %v", err)
	}
	if data, err := os.ReadFile(filepath.Join(other.Folder, "work", "login.json")); err != nil || string(data) != "login" {
		t.Fatalf("the other application reads the login %q, %v", data, err)
	}
}

// contract: account.home.shared-root-of-the-system
// The shared root is SOKSAK_ACCOUNTS_DIR when the process has it, soksak/accounts of the user data folder otherwise, and a value
// that is not an absolute path is refused.
func TestTheSharedRootIsTheVariableOrTheUserDataFolder(t *testing.T) {
	folder := t.TempDir()
	t.Setenv("SOKSAK_ACCOUNTS_DIR", folder+"/")
	if root, err := AccountsRoot(); err != nil || root != folder {
		t.Fatalf("the root of SOKSAK_ACCOUNTS_DIR is %q, %v", root, err)
	}
	for _, value := range []string{"", "accounts"} {
		t.Setenv("SOKSAK_ACCOUNTS_DIR", value)
		if _, err := AccountsRoot(); err == nil || err.Error() != "SOKSAK_ACCOUNTS_DIR "+value+" is not an absolute path" {
			t.Fatalf("SOKSAK_ACCOUNTS_DIR %q answered %v", value, err)
		}
	}
	if err := os.Unsetenv("SOKSAK_ACCOUNTS_DIR"); err != nil {
		t.Fatal(err)
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	data, err := system.UserDataFolder()
	if err != nil {
		t.Fatal(err)
	}
	if root, err := AccountsRoot(); err != nil || root != filepath.Join(data, "soksak", "accounts") {
		t.Fatalf("the root without SOKSAK_ACCOUNTS_DIR is %q, %v", root, err)
	}
}

// contract: account.home.creates-a-private-folder
func TestAnAccountHomeIsCreatedPrivateWithItsKind(t *testing.T) {
	root := filepath.Join(t.TempDir(), "soksak", "accounts")
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatal(err)
	}
	home := filepath.Join(root, "agents", "work")
	for _, folder := range []string{root, filepath.Join(root, "agents"), home} {
		if mode := modeOf(t, folder); mode != 0o700 {
			t.Fatalf("%s has the mode %o", folder, mode)
		}
	}
	if kind := accountKindOf(t, home); kind != "{\"format\":1,\"kind\":\"claude\"}\n" {
		t.Fatalf("the kind file holds %q", kind)
	}
	if mode := modeOf(t, filepath.Join(home, ".soksak-account.json")); mode != 0o600 {
		t.Fatalf("the kind file has the mode %o", mode)
	}
}

// contract: account.home.reuses-a-home-of-the-same-kind
func TestAnAccountHomeOfTheSameKindIsReusedAndOfAnotherKindRefused(t *testing.T) {
	root := t.TempDir()
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatal(err)
	}
	home := filepath.Join(root, "agents", "work")
	if err := os.WriteFile(filepath.Join(home, "login.json"), []byte("login"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(home, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatalf("a home of the same kind answered %v", err)
	}
	if data, err := os.ReadFile(filepath.Join(home, "login.json")); err != nil || string(data) != "login" || modeOf(t, home) != 0o700 {
		t.Fatalf("the reused home holds %q, %v with the mode %o", data, err, modeOf(t, home))
	}
	if err := AccountHomeCreate(root, "agents", "work", "codex"); err == nil || err.Error() != "the home of account work holds an account of kind claude" {
		t.Fatalf("a home of another kind answered %v", err)
	}
	empty := filepath.Join(root, "agents", "empty")
	if err := os.MkdirAll(empty, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := AccountHomeCreate(root, "agents", "empty", "codex"); err != nil || accountKindOf(t, empty) != "{\"format\":1,\"kind\":\"codex\"}\n" {
		t.Fatalf("an empty home answered %v", err)
	}
	unknown := filepath.Join(root, "agents", "unknown")
	if err := os.MkdirAll(unknown, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(unknown, "login.json"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := AccountHomeCreate(root, "agents", "unknown", "claude"); err == nil || err.Error() != "the home of account unknown records no kind" {
		t.Fatalf("a home without a kind answered %v", err)
	}
	if err := os.WriteFile(filepath.Join(unknown, ".soksak-account.json"), []byte(`{"kind":"claude"}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := AccountHomeCreate(root, "agents", "unknown", "claude"); err == nil ||
		err.Error() != "account home unknown: .soksak-account.json is not {format: 1, kind}" {
		t.Fatalf("a kind file of another form answered %v", err)
	}
}

// contract: account.home.moves-the-home-of-the-data-folder
// The home of an earlier version that a record names moves into the shared root with its files and receives its kind and mode
// 0700; a second read changes nothing, and a folder that no record names stays.
func TestAccountHomesMoveTheHomeOfTheDataFolderOnce(t *testing.T) {
	root, config := filepath.Join(t.TempDir(), "accounts"), t.TempDir()
	earlier := filepath.Join(config, "plugin-data", "agents", "accounts")
	for _, id := range []string{"work", "removed"} {
		if err := os.MkdirAll(filepath.Join(earlier, id), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(earlier, id, "login.json"), []byte(id), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	records := []AccountRecord{{ID: "work", Kind: "claude"}, {ID: "personal", Kind: "codex"}}
	folder, moves, err := moveAccountHomes(root, config, "agents", records)
	if err != nil {
		t.Fatal(err)
	}
	home := filepath.Join(root, "agents", "work")
	want := []accountHomeMove{{ID: "work", From: filepath.Join(earlier, "work"), Home: home, Result: "rename"}}
	if folder != filepath.Join(root, "agents") || !slices.Equal(moves, want) {
		t.Fatalf("the move answered %q, %+v", folder, moves)
	}
	if data, err := os.ReadFile(filepath.Join(home, "login.json")); err != nil || string(data) != "work" {
		t.Fatalf("the moved home holds %q, %v", data, err)
	}
	if accountKindOf(t, home) != "{\"format\":1,\"kind\":\"claude\"}\n" || modeOf(t, home) != 0o700 {
		t.Fatalf("the moved home has the kind %q and the mode %o", accountKindOf(t, home), modeOf(t, home))
	}
	if _, err := os.Lstat(filepath.Join(earlier, "work")); !os.IsNotExist(err) {
		t.Fatalf("the home of the data folder stays: %v", err)
	}
	if _, err := os.Lstat(filepath.Join(earlier, "removed", "login.json")); err != nil {
		t.Fatalf("a folder that no record names moved: %v", err)
	}
	if _, moves, err = moveAccountHomes(root, config, "agents", records); err != nil || len(moves) != 0 {
		t.Fatalf("a second read answered %+v, %v", moves, err)
	}
	if reply, err := AccountHomes(root, config, "agents", records); err != nil || reply.Folder != folder {
		t.Fatalf("accountHomes answered %+v, %v", reply, err)
	}
}

// contract: account.home.keeps-both-homes
func TestAccountHomesKeepBothHomesWhenTheSharedRootHoldsOne(t *testing.T) {
	root, config := t.TempDir(), t.TempDir()
	if err := AccountHomeCreate(root, "agents", "work", "claude"); err != nil {
		t.Fatal(err)
	}
	from := filepath.Join(config, "plugin-data", "agents", "accounts", "work")
	if err := os.MkdirAll(from, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(from, "login.json"), []byte("earlier"), 0o600); err != nil {
		t.Fatal(err)
	}
	_, moves, err := moveAccountHomes(root, config, "agents", []AccountRecord{{ID: "work", Kind: "claude"}})
	home := filepath.Join(root, "agents", "work")
	if err != nil || !slices.Equal(moves, []accountHomeMove{{ID: "work", From: from, Home: home, Result: "kept"}}) {
		t.Fatalf("the move answered %+v, %v", moves, err)
	}
	if _, err := os.Lstat(filepath.Join(home, "login.json")); !os.IsNotExist(err) {
		t.Fatalf("the home of the shared root changed: %v", err)
	}
	if data, err := os.ReadFile(filepath.Join(from, "login.json")); err != nil || string(data) != "earlier" {
		t.Fatalf("the home of the data folder holds %q, %v", data, err)
	}
}

// contract: account.home.copies-to-another-volume
// A home that moves to another volume is copied with its folders, the modes of its files and its symbolic links.
func TestACopiedHomeKeepsItsFilesTheirModesAndItsLinks(t *testing.T) {
	from, to := filepath.Join(t.TempDir(), "work"), filepath.Join(t.TempDir(), "work")
	if err := os.MkdirAll(filepath.Join(from, "sessions"), 0o755); err != nil {
		t.Fatal(err)
	}
	for name, mode := range map[string]os.FileMode{"login.json": 0o600, "sessions/run.sh": 0o755} {
		if err := os.WriteFile(filepath.Join(from, name), []byte(name), mode); err != nil {
			t.Fatal(err)
		}
		if err := os.Chmod(filepath.Join(from, name), mode); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Symlink("login.json", filepath.Join(from, "current")); err != nil {
		t.Fatal(err)
	}
	if err := copyAccountHome(from, to); err != nil {
		t.Fatal(err)
	}
	for name, mode := range map[string]os.FileMode{"login.json": 0o600, "sessions/run.sh": 0o755, "sessions": 0o700, ".": 0o700} {
		if got := modeOf(t, filepath.Join(to, name)); got != mode {
			t.Fatalf("%s has the mode %o, want %o", name, got, mode)
		}
	}
	if data, err := os.ReadFile(filepath.Join(to, "sessions", "run.sh")); err != nil || string(data) != "sessions/run.sh" {
		t.Fatalf("the copied file holds %q, %v", data, err)
	}
	if link, err := os.Readlink(filepath.Join(to, "current")); err != nil || link != "login.json" {
		t.Fatalf("the copied link is %q, %v", link, err)
	}
}

// contract: account.home.refuses-an-identifier
func TestAnAccountHomeRefusesAnIdentifierAKindAndAPlugin(t *testing.T) {
	root, config := t.TempDir(), t.TempDir()
	accepted := t.TempDir()
	for _, id := range []string{"work", "9", "_", "-", "work_2-b", "a234567890123456789012345678901234567890"} {
		if err := AccountHomeCreate(accepted, "plugin-x", id, "claude"); err != nil {
			t.Fatalf("id %q answered %v", id, err)
		}
	}
	for _, id := range []string{"", "Account", "../x", "a/b", "a.b", "a b", "a2345678901234567890123456789012345678901"} {
		want := "account home " + id + " is not an account identifier"
		if err := AccountHomeCreate(root, "plugin-x", id, "claude"); err == nil || err.Error() != want {
			t.Fatalf("id %q answered %v", id, err)
		}
		if _, err := AccountHomes(root, config, "plugin-x", []AccountRecord{{ID: id, Kind: "claude"}}); err == nil || err.Error() != want {
			t.Fatalf("the record of id %q answered %v", id, err)
		}
	}
	for _, kind := range []string{"", "Claude", "../x"} {
		if err := AccountHomeCreate(root, "plugin-x", "work", kind); err == nil || err.Error() != "account home: kind "+kind+" is not a kind" {
			t.Fatalf("kind %q answered %v", kind, err)
		}
	}
	for _, plugin := range []string{"..", "a/b", "X"} {
		want := "account home: plugin " + plugin + " is not a plugin identifier"
		if err := AccountHomeCreate(root, plugin, "account-1", "claude"); err == nil || err.Error() != want {
			t.Fatalf("plugin %q answered %v", plugin, err)
		}
		if _, err := AccountHomes(root, config, plugin, nil); err == nil || err.Error() != want {
			t.Fatalf("the homes of plugin %q answered %v", plugin, err)
		}
	}
	if err := AccountHomeCreate("accounts", "plugin-x", "work", "claude"); err == nil || err.Error() != "SOKSAK_ACCOUNTS_DIR accounts is not an absolute path" {
		t.Fatalf("a relative root answered %v", err)
	}
	for _, folder := range []string{root, config} {
		if entries, err := os.ReadDir(folder); err != nil || len(entries) != 0 {
			t.Fatalf("a refusal wrote %v, %v", entries, err)
		}
	}
}
