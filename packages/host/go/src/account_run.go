package host

// The account runs and account homes of a plugin (docs/spec/native-surfaces.md#account-runs): the workbench runs the account
// programs of a plugin for the settings tab, where no view of the plugin runs, in the data folder of the plugin, and the homes of
// the accounts are folders of the shared root that every application uses (docs/spec/plugins.md#account-homes).

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/sok/go/src"
)

var (
	// accountIdentifier is the form of the identifier of an account home, which the person enters (docs/spec/plugins.md#accounts).
	accountIdentifier = regexp.MustCompile(`^[a-z0-9_-]{1,40}$`)
	// accountPluginIdentifier is the form of a plugin identifier, so the folder of a plugin never leaves the data folders.
	accountPluginIdentifier = regexp.MustCompile(`^[a-z][a-z0-9-]*$`)
)

// accountHomesFolder is the folder of the account homes of an earlier version in the data folder of a plugin, which accountHomes
// moves into the shared root (docs/spec/plugins.md#account-homes).
const accountHomesFolder = "accounts"

// accountKindFile is the file of a home that names the kind of its account, so an add of another kind refuses the home.
const accountKindFile = ".soksak-account.json"

// AccountsRootVariable is the environment variable that replaces the shared root of the account homes.
const AccountsRootVariable = "SOKSAK_ACCOUNTS_DIR"

// AccountRunRequest is the argument of accountRun: the plugin, its programs declaration, the run that the workbench chose, the
// declared name and the argument texts.
type AccountRunRequest struct {
	Plugin   string          `json:"plugin"`
	Programs json.RawMessage `json:"programs"`
	Run      uint64          `json:"run"`
	Name     string          `json:"name"`
	Args     []string        `json:"args"`
}

// AccountRunCancelRequest is the argument of accountRunCancel: the plugin and the run that ends.
type AccountRunCancelRequest struct {
	Plugin string `json:"plugin"`
	Run    uint64 `json:"run"`
}

// AccountRecord is a record of the plugin key accounts: the identifier and the kind of an account.
type AccountRecord struct {
	ID   string `json:"id"`
	Kind string `json:"kind"`
}

// AccountHomesRequest is the argument of accountHomes: the plugin and its records.
type AccountHomesRequest struct {
	Plugin   string          `json:"plugin"`
	Accounts []AccountRecord `json:"accounts"`
}

// AccountHomeRequest is the argument of accountHomeCreate.
type AccountHomeRequest struct {
	Plugin string `json:"plugin"`
	ID     string `json:"id"`
	Kind   string `json:"kind"`
}

// AccountHomesReply is the answer of accountHomes: the absolute path of the folder of the homes of the plugin in the shared root.
type AccountHomesReply struct {
	Folder string `json:"folder"`
}

// accountKind is the content of the kind file of a home.
type accountKind struct {
	Format int    `json:"format"`
	Kind   string `json:"kind"`
}

// checkAccountRun checks an account run against the declarations of plugin: the refusals of a view run, and a program that is a
// plugin path or a bare name, because the run has no project folder. The working directory is the data folder of the plugin.
func checkAccountRun(declared map[string]programDeclaration, plugin, name string, args []string, dataFolder string) (programRunSpec, error) {
	spec, err := checkDeclaredRun(declared, plugin, name, args, dataFolder)
	if err != nil {
		return programRunSpec{}, err
	}
	if !strings.HasPrefix(spec.Program, sok.ProgramPluginPrefix) && strings.Contains(spec.Program, "/") {
		return programRunSpec{}, fmt.Errorf("program %s must be a plugin path or a bare name in an account run", name)
	}
	return spec, nil
}

// AccountsRoot returns the shared root of the account homes: SOKSAK_ACCOUNTS_DIR when the process has it, and soksak/accounts of
// the user data folder of the system otherwise (docs/spec/plugins.md#account-homes).
func AccountsRoot() (string, error) {
	if value, set := os.LookupEnv(AccountsRootVariable); set {
		if !filepath.IsAbs(value) {
			return "", fmt.Errorf("%s %s is not an absolute path", AccountsRootVariable, value)
		}
		return filepath.Clean(value), nil
	}
	system, err := platform.Current()
	if err != nil {
		return "", err
	}
	data, err := system.UserDataFolder()
	if err != nil {
		return "", err
	}
	return filepath.Join(data, "soksak", "accounts"), nil
}

// accountHomesOf returns the folder of the homes of plugin in the shared root, which it does not create.
func accountHomesOf(root, plugin string) (string, error) {
	if !accountPluginIdentifier.MatchString(plugin) {
		return "", fmt.Errorf("account home: plugin %s is not a plugin identifier", plugin)
	}
	if !filepath.IsAbs(root) {
		return "", fmt.Errorf("%s %s is not an absolute path", AccountsRootVariable, root)
	}
	return filepath.Join(root, plugin), nil
}

// checkAccountRecord refuses an identifier and a kind outside their forms, so no path leaves the folder of the homes.
func checkAccountRecord(id, kind string) error {
	if !accountIdentifier.MatchString(id) {
		return fmt.Errorf("account home %s is not an account identifier", id)
	}
	if !accountPluginIdentifier.MatchString(kind) {
		return fmt.Errorf("account home: kind %s is not a kind", kind)
	}
	return nil
}

// accountHomeMove is what accountHomes did with the home of an earlier version of a record: moved it into the shared root, by
// rename or by copy, or kept it because the shared root holds a home of the identifier.
type accountHomeMove struct {
	ID     string
	From   string
	Home   string
	Result string
}

// AccountHomes moves the home of an earlier version of each record, accounts/<id> of the data folder of plugin in configDir, into
// the shared root when the shared root holds no home of that identifier, writes host.account.home.moved or host.account.home.kept
// for each such home, and answers the folder of the homes of plugin in the shared root.
func AccountHomes(root, configDir, plugin string, records []AccountRecord) (AccountHomesReply, error) {
	folder, moves, err := moveAccountHomes(root, configDir, plugin, records)
	for _, move := range moves {
		fields := map[string]any{"plugin": plugin, "id": move.ID, "from": move.From, "home": move.Home}
		if move.Result == accountHomeKept {
			fields["reason"] = "the shared root holds a home of this identifier, so the account uses it and the home of the data folder stays"
			EmitHost(LevelWarn, "host.account.home.kept", fields)
			continue
		}
		fields["move"] = move.Result
		EmitHost(LevelInfo, "host.account.home.moved", fields)
	}
	if err != nil {
		return AccountHomesReply{}, err
	}
	return AccountHomesReply{Folder: folder}, nil
}

// The results of an accountHomeMove.
const (
	accountHomeRenamed = "rename"
	accountHomeCopied  = "copy"
	accountHomeKept    = "kept"
)

// moveAccountHomes moves the homes of an earlier version of records into the shared root and answers the folder of the homes of
// plugin and what it did with each home of an earlier version, up to the first failure.
func moveAccountHomes(root, configDir, plugin string, records []AccountRecord) (string, []accountHomeMove, error) {
	folder, err := accountHomesOf(root, plugin)
	if err != nil {
		return "", nil, err
	}
	if !filepath.IsAbs(configDir) {
		return "", nil, fmt.Errorf("account home: configuration directory %q is not absolute", configDir)
	}
	for _, record := range records {
		if err := checkAccountRecord(record.ID, record.Kind); err != nil {
			return "", nil, err
		}
	}
	earlier := filepath.Join(configDir, pluginData, plugin, accountHomesFolder)
	moves := []accountHomeMove{}
	for _, record := range records {
		move, err := moveAccountHome(filepath.Join(earlier, record.ID), folder, record)
		if err != nil {
			return "", moves, fmt.Errorf("account home %s: %w", record.ID, err)
		}
		if move != nil {
			moves = append(moves, *move)
		}
	}
	return folder, moves, nil
}

// moveAccountHome moves the home from of record into the folder of the homes when the folder holds no home of its identifier, and
// answers what it did, or nil when from does not exist.
func moveAccountHome(from, folder string, record AccountRecord) (*accountHomeMove, error) {
	if _, err := os.Lstat(from); errors.Is(err, fs.ErrNotExist) {
		return nil, nil
	} else if err != nil {
		return nil, err
	}
	home := filepath.Join(folder, record.ID)
	move := &accountHomeMove{ID: record.ID, From: from, Home: home, Result: accountHomeRenamed}
	if _, err := os.Lstat(home); err == nil {
		move.Result = accountHomeKept
		return move, nil
	} else if !errors.Is(err, fs.ErrNotExist) {
		return nil, err
	}
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	if err := system.CreatePrivateDirectories(folder); err != nil {
		return nil, err
	}
	if err := os.Rename(from, home); err != nil && system.OtherVolume(err) {
		// The shared root is on another volume, where no rename reaches, so the home is copied and its source removed after the copy.
		move.Result = accountHomeCopied
		if err := copyAccountHome(from, home); err != nil {
			return nil, errors.Join(err, os.RemoveAll(home))
		}
		if err := os.RemoveAll(from); err != nil {
			return nil, err
		}
	} else if err != nil {
		return nil, err
	}
	if err := system.SetFileMode(home, 0o700); err != nil {
		return nil, err
	}
	if err := writeAccountKind(system, home, record.Kind); err != nil {
		return nil, err
	}
	return move, nil
}

// copyAccountHome copies the folder from to the new folder to: its folders with mode 0700, its regular files with their modes and
// its symbolic links.
// os.CopyFS refuses a symbolic link and gives a copied file the mode 0666 with the execute bits of its source, so a login file of
// mode 0600 would lose its mode; the copy is written here for that.
func copyAccountHome(from, to string) error {
	return filepath.WalkDir(from, func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		relative, err := filepath.Rel(from, path)
		if err != nil {
			return err
		}
		target := filepath.Join(to, relative)
		info, err := entry.Info()
		if err != nil {
			return err
		}
		switch {
		case entry.IsDir():
			// A folder of a home is private to the user, as the home is.
			return os.Mkdir(target, 0o700)
		case info.Mode()&fs.ModeSymlink != 0:
			link, err := os.Readlink(path)
			if err != nil {
				return err
			}
			return os.Symlink(link, target)
		case info.Mode().IsRegular():
			return copyAccountFile(path, target, info.Mode().Perm())
		}
		return fmt.Errorf("%s is neither a folder, a regular file nor a symbolic link", path)
	})
}

// copyAccountFile copies the regular file from to the new file to with mode.
func copyAccountFile(from, to string, mode fs.FileMode) error {
	source, err := os.Open(from)
	if err != nil {
		return err
	}
	defer source.Close()
	target, err := os.OpenFile(to, os.O_CREATE|os.O_EXCL|os.O_WRONLY, mode)
	if err != nil {
		return err
	}
	if _, err := io.Copy(target, source); err != nil {
		return errors.Join(err, target.Close())
	}
	if err := target.Close(); err != nil {
		return err
	}
	// The mask of the process clears bits of the mode of a new file, so the copy takes the mode of its source again.
	return os.Chmod(to, mode)
}

// readAccountKind reads the kind file of home; a missing file answers "".
func readAccountKind(home, id string) (string, error) {
	data, err := os.ReadFile(filepath.Join(home, accountKindFile))
	if errors.Is(err, fs.ErrNotExist) {
		return "", nil
	}
	if err != nil {
		return "", err
	}
	var kind accountKind
	decoder := json.NewDecoder(strings.NewReader(string(data)))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&kind); err != nil || kind.Format != 1 || !accountPluginIdentifier.MatchString(kind.Kind) {
		return "", fmt.Errorf("account home %s: %s is not {format: 1, kind}", id, accountKindFile)
	}
	return kind.Kind, nil
}

// writeAccountKind writes the kind file of home when home has none; a file that another writer wrote first is read again.
func writeAccountKind(system platform.Platform, home, kind string) error {
	data, err := json.Marshal(accountKind{Format: 1, Kind: kind})
	if err != nil {
		return err
	}
	file, err := system.CreatePrivateFile(filepath.Join(home, accountKindFile))
	if errors.Is(err, fs.ErrExist) {
		return nil
	}
	if err != nil {
		return err
	}
	if _, err := file.Write(append(data, '\n')); err != nil {
		return errors.Join(err, file.Close())
	}
	return file.Close()
}

// AccountHomeCreate creates the home of the account id of the kind with mode 0700 and the folders above it, or reuses the home of
// the same kind that another application created (docs/spec/plugins.md#account-homes).
func AccountHomeCreate(root, plugin, id, kind string) error {
	folder, err := accountHomesOf(root, plugin)
	if err != nil {
		return err
	}
	if err := checkAccountRecord(id, kind); err != nil {
		return err
	}
	home := filepath.Join(folder, id)
	system, err := platform.Current()
	if err != nil {
		return fmt.Errorf("account home %s: %w", id, err)
	}
	if err := system.CreatePrivateDirectories(home); err != nil {
		return fmt.Errorf("account home %s: %w", id, err)
	}
	held, err := readAccountKind(home, id)
	if err != nil {
		return err
	}
	if held == "" {
		entries, err := os.ReadDir(home)
		if err != nil {
			return fmt.Errorf("account home %s: %w", id, err)
		}
		if len(entries) != 0 {
			return fmt.Errorf("the home of account %s records no kind", id)
		}
		if err := writeAccountKind(system, home, kind); err != nil {
			return fmt.Errorf("account home %s: %w", id, err)
		}
		// Another application may have written the kind file between the read and the write, so the file that stands decides.
		if held, err = readAccountKind(home, id); err != nil {
			return err
		}
	}
	if held != kind {
		return fmt.Errorf("the home of account %s holds an account of kind %s", id, held)
	}
	// The creation leaves the mode of a folder that exists, so the home takes 0700 also when it existed.
	if err := system.SetFileMode(home, 0o700); err != nil {
		return fmt.Errorf("account home %s: %w", id, err)
	}
	return nil
}

// AccountRun runs an account program of a plugin in the window of the page (docs/spec/native-surfaces.md#account-runs). It answers
// the exit of the program, and the ProgramEnd of a run that a cancel or the end of the window ended.
func (h *Host) AccountRun(ctx context.Context, reqJSON json.RawMessage) (ProgramRunReply, error) {
	req, err := argument[AccountRunRequest]("request", reqJSON)
	if err != nil {
		return ProgramRunReply{}, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return ProgramRunReply{}, err
	}
	owner := map[string]any{"plugin": req.Plugin, "run": req.Run, "name": req.Name}
	refuse := func(err error) (ProgramRunReply, error) {
		EmitHost(LevelError, "host.program.refused", map[string]any{"plugin": req.Plugin, "run": req.Run, "name": req.Name, "reason": err.Error()})
		return ProgramRunReply{}, err
	}
	if req.Run == 0 {
		return refuse(fmt.Errorf("program run: run must be a positive integer"))
	}
	if !accountPluginIdentifier.MatchString(req.Plugin) {
		return refuse(fmt.Errorf("account home: plugin %s is not a plugin identifier", req.Plugin))
	}
	declared, err := parseProgramDeclarations(req.Programs)
	if err != nil {
		return refuse(err)
	}
	dataFolder, err := PluginDataFolder(s.sidecars.configDir, req.Plugin)
	if err != nil {
		return refuse(err)
	}
	spec, err := checkAccountRun(declared, req.Plugin, req.Name, req.Args, dataFolder)
	if err != nil {
		return refuse(err)
	}
	// The run belongs to the window and ends with its cancel or the window, not with the call that started it.
	runContext, cancel := context.WithCancelCause(context.Background())
	defer cancel(nil)
	if err := s.programs.beginAccount(req.Plugin, req.Run, cancel); err != nil {
		return refuse(err)
	}
	defer s.programs.finish(programRunKey{surface: req.Plugin, id: req.Run, account: true})
	return s.executeProgramRun(runContext, owner, req.Plugin, req.Name, spec)
}

// AccountRunCancel ends the open account run of a plugin. A run that is not open is left alone, so a repeated cancel changes nothing.
func (h *Host) AccountRunCancel(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[AccountRunCancelRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	s.programs.cancelAccount(req.Plugin, req.Run)
	return nil
}

// AccountHomes moves the homes of an earlier version of the records of a plugin into the shared root and answers the folder of the
// homes of the plugin there.
func (h *Host) AccountHomes(ctx context.Context, reqJSON json.RawMessage) (AccountHomesReply, error) {
	req, err := argument[AccountHomesRequest]("request", reqJSON)
	if err != nil {
		return AccountHomesReply{}, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return AccountHomesReply{}, err
	}
	root, err := AccountsRoot()
	if err != nil {
		return AccountHomesReply{}, err
	}
	return AccountHomes(root, s.sidecars.configDir, req.Plugin, req.Accounts)
}

// AccountHomeCreate creates or reuses the home of an account of a plugin in the shared root.
func (h *Host) AccountHomeCreate(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[AccountHomeRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	if _, err := h.surface(ctx); err != nil {
		return err
	}
	root, err := AccountsRoot()
	if err != nil {
		return err
	}
	return AccountHomeCreate(root, req.Plugin, req.ID, req.Kind)
}
