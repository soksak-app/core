//go:build linux

package linux

// The application folder of Linux and its release (docs/spec/installation.md#application-forms). The folder holds the executable
// `sok-<host>`, `sok`, the shared object of packages/native, the pages of an application that reads them at run time, and the
// file `version`; the release is the gzip tar of the folder.

import (
	"archive/tar"
	"compress/gzip"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"unicode"
	"unicode/utf8"
)

// versionFile is the file of the application folder that declares its core version and marks the folder as an application.
const versionFile = "version"

// executablePrefix is the prefix of the name of the executable of the application, `sok-<host>`.
const executablePrefix = "sok-"

// IsBundle reports whether the folder holds the regular file version. A path that does not exist, or that is a file, is no
// application folder.
func (linux) IsBundle(path string) (bool, error) {
	info, err := os.Stat(filepath.Join(path, versionFile))
	if errors.Is(err, os.ErrNotExist) || errors.Is(err, syscall.ENOTDIR) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return info.Mode().IsRegular(), nil
}

// ExecutableBundle is the folder of the executable when that folder is an application folder.
func (system linux) ExecutableBundle(executable string) (string, error) {
	folder := filepath.Dir(executable)
	application, err := system.IsBundle(folder)
	if err != nil || !application {
		return "", err
	}
	return folder, nil
}

// BundleVersion reads the version of the file version, which holds the version and one newline.
func (linux) BundleVersion(bundle string) (string, error) {
	file := filepath.Join(bundle, versionFile)
	data, err := os.ReadFile(file)
	if err != nil {
		return "", err
	}
	text := string(data)
	version, found := strings.CutSuffix(text, "\n")
	if !found || version == "" || !utf8.ValidString(version) || strings.IndexFunc(version, func(character rune) bool {
		return unicode.IsSpace(character) || unicode.IsControl(character)
	}) >= 0 {
		return "", fmt.Errorf("%s: the version file must hold the version and one newline, found %q", file, text)
	}
	return version, nil
}

// ExtractBundle extracts the gzip tar release into folder. It accepts only regular files and folders, rejects absolute names and
// `..`, and gives each file mode 0755 when its entry has an execute bit and 0644 otherwise.
func (linux) ExtractBundle(release, folder string) error {
	file, err := os.Open(release)
	if err != nil {
		return err
	}
	defer file.Close()
	unzipped, err := gzip.NewReader(file)
	if err != nil {
		return fmt.Errorf("%s: %w", release, err)
	}
	reader := tar.NewReader(unzipped)
	for {
		header, err := reader.Next()
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return fmt.Errorf("%s: %w", release, err)
		}
		name := strings.TrimSuffix(header.Name, "/")
		if name == "" || strings.HasPrefix(name, "/") || strings.Contains("/"+name+"/", "/../") {
			return fmt.Errorf("release entry %s leaves the folder", header.Name)
		}
		path := filepath.Join(folder, filepath.FromSlash(name))
		switch header.Typeflag {
		case tar.TypeDir:
			if err := os.MkdirAll(path, 0o755); err != nil {
				return err
			}
			continue
		case tar.TypeReg:
		default:
			return fmt.Errorf("release entry %s is neither a regular file nor a folder", header.Name)
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return err
		}
		mode := os.FileMode(0o644)
		if header.Mode&0o111 != 0 {
			mode = 0o755
		}
		if err := writeEntry(path, reader, mode); err != nil {
			return err
		}
	}
}

// writeEntry writes the content of a release entry to a new file and sets its mode, which the umask does not narrow.
func writeEntry(path string, content io.Reader, mode os.FileMode) error {
	file, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, mode)
	if err != nil {
		return err
	}
	if _, err := io.Copy(file, content); err != nil {
		return errors.Join(fmt.Errorf("%s: %w", path, err), file.Close())
	}
	if err := file.Close(); err != nil {
		return err
	}
	return os.Chmod(path, mode)
}

// CopyBundle copies the application folder source to destination, which must not exist: os.CopyFS copies the folders, the
// regular files with their execute bits, and the symbolic links as links.
func (linux) CopyBundle(source, destination string) error {
	if _, err := os.Lstat(destination); err == nil {
		return fmt.Errorf("%s: %w", destination, os.ErrExist)
	} else if !errors.Is(err, os.ErrNotExist) {
		return err
	}
	return os.CopyFS(destination, os.DirFS(source))
}

// applicationExecutable is the executable of the application folder: the one file whose name begins with sok-.
func applicationExecutable(folder string) (string, error) {
	entries, err := os.ReadDir(folder)
	if err != nil {
		return "", err
	}
	var found []string
	for _, entry := range entries {
		if strings.HasPrefix(entry.Name(), executablePrefix) {
			found = append(found, filepath.Join(folder, entry.Name()))
		}
	}
	if len(found) != 1 {
		return "", fmt.Errorf("%s: the application folder holds %d executables sok-<host>, not one", folder, len(found))
	}
	return found[0], nil
}

// activationVariables are the variables of the startup notification that ask the window manager or the compositor to
// activate the window of a started application: DESKTOP_STARTUP_ID on X11 and XDG_ACTIVATION_TOKEN on Wayland. GTK reads
// them at its start and removes them from its own environment.
var activationVariables = []string{"DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"}

// OpenApplication starts the executable of the application folder with the arguments in a new session, with the standard input
// and output on /dev/null and the standard error of sok. A start without activation removes the activation variables from the
// environment of the application, so it asks for no activation and the window manager or the compositor keeps the active
// window; a start with activation passes the environment of sok unchanged. The application outlives sok, which ends after
// the update; the init process reaps it then.
func (linux) OpenApplication(bundle string, arguments []string, activate bool) error {
	executable, err := applicationExecutable(bundle)
	if err != nil {
		return err
	}
	command := exec.Command(executable, arguments...)
	if !activate {
		// An entry of the environment without "=" defines no variable, so it is no activation variable and is passed unchanged.
		command.Env = slices.DeleteFunc(os.Environ(), func(variable string) bool {
			return slices.ContainsFunc(activationVariables, func(name string) bool {
				return strings.HasPrefix(variable, name+"=")
			})
		})
	}
	command.Stderr = os.Stderr
	command.SysProcAttr = &syscall.SysProcAttr{Setsid: true}
	if err := command.Start(); err != nil {
		return fmt.Errorf("start %s: %w", executable, err)
	}
	return command.Process.Release()
}
