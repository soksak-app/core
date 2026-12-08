//go:build windows

package windows

// The application folder of Windows and its release (docs/spec/installation.md#application-forms). The folder holds the executable
// `sok-<host>.exe`, `sok.exe`, the pages of an application that reads them at run time, and the file `version` of the Linux form;
// the release is the zip of the folder.

import (
	"archive/zip"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"unicode"
	"unicode/utf8"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// versionFile is the file of the application folder that declares its core version and marks the folder as an application.
const versionFile = "version"

// The values of a zip entry that the extraction reads (APPNOTE.TXT 4.4.2 and 4.4.4): the creators whose external attributes hold a
// Unix mode, the flags of an encrypted entry and of a UTF-8 name, and FILE_ATTRIBUTE_REPARSE_POINT of a Windows creator.
const (
	creatorUnix           = 3
	creatorMacOSX         = 19
	flagEncrypted         = 0x1
	flagUTF8              = 0x800
	attributeReparsePoint = 0x400
)

// IsBundle reports whether the folder holds the regular file version. A path that does not exist, or that is a file, is no
// application folder.
func (windows) IsBundle(path string) (bool, error) {
	info, err := os.Stat(filepath.Join(path, versionFile))
	if errors.Is(err, os.ErrNotExist) || errors.Is(err, syscall.ERROR_PATH_NOT_FOUND) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return info.Mode().IsRegular(), nil
}

// ExecutableBundle is the folder of the executable when that folder is an application folder.
func (system windows) ExecutableBundle(executable string) (string, error) {
	folder := filepath.Dir(executable)
	application, err := system.IsBundle(folder)
	if err != nil || !application {
		return "", err
	}
	return folder, nil
}

// BundleVersion reads the version of the file version, which holds the version and one newline.
func (windows) BundleVersion(bundle string) (string, error) {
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

// ExtractBundle extracts the zip release into folder. It accepts only regular files and folders: it refuses a name that leaves the
// folder or that Windows reads as a volume or a stream, an entry that is a symbolic link or another kind of file, an encrypted entry,
// and a name outside ASCII whose code page the zip does not record. Windows keeps no file modes, so each file takes the access of
// its folder.
func (windows) ExtractBundle(release, folder string) error {
	reader, err := zip.OpenReader(release)
	if err != nil {
		return fmt.Errorf("%s: %w", release, err)
	}
	defer reader.Close()
	for _, entry := range reader.File {
		if err := checkEntry(entry); err != nil {
			return err
		}
		name := strings.TrimSuffix(entry.Name, "/")
		path := filepath.Join(folder, filepath.FromSlash(name))
		if strings.HasSuffix(entry.Name, "/") || entry.Mode().IsDir() {
			if err := os.MkdirAll(path, 0o755); err != nil {
				return err
			}
			continue
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return err
		}
		if err := writeEntry(path, entry); err != nil {
			return err
		}
	}
	return nil
}

// checkEntry refuses an entry that the extraction does not accept.
func checkEntry(entry *zip.File) error {
	name := strings.TrimSuffix(entry.Name, "/")
	if name == "" || strings.HasPrefix(name, "/") || strings.ContainsAny(name, `\:`) || strings.Contains("/"+name+"/", "/../") {
		return fmt.Errorf("release entry %s leaves the folder", entry.Name)
	}
	creator := entry.CreatorVersion >> 8
	unixMode := creator == creatorUnix || creator == creatorMacOSX
	if unixMode && entry.Mode()&(os.ModeType&^os.ModeDir) != 0 || !unixMode && entry.ExternalAttrs&attributeReparsePoint != 0 {
		return fmt.Errorf("release entry %s is neither a regular file nor a folder", entry.Name)
	}
	if entry.Flags&flagEncrypted != 0 {
		return fmt.Errorf("release entry %s is encrypted", entry.Name)
	}
	if entry.Flags&flagUTF8 == 0 && strings.IndexFunc(entry.Name, func(character rune) bool { return character > unicode.MaxASCII }) >= 0 {
		return fmt.Errorf("release entry %s is named outside ASCII without the UTF-8 flag", entry.Name)
	}
	return nil
}

// writeEntry writes the content of a release entry to a new file.
func writeEntry(path string, entry *zip.File) error {
	content, err := entry.Open()
	if err != nil {
		return fmt.Errorf("release entry %s: %w", entry.Name, err)
	}
	defer content.Close()
	file, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o644)
	if err != nil {
		return err
	}
	if _, err := io.Copy(file, content); err != nil {
		return errors.Join(fmt.Errorf("%s: %w", path, err), file.Close())
	}
	return file.Close()
}

// CopyBundle copies the application folder source to destination, which must not exist: os.CopyFS copies the folders and the
// regular files.
func (windows) CopyBundle(source, destination string) error {
	if _, err := os.Lstat(destination); err == nil {
		return fmt.Errorf("%s: %w", destination, os.ErrExist)
	} else if !errors.Is(err, os.ErrNotExist) {
		return err
	}
	return os.CopyFS(destination, os.DirFS(source))
}

// executablePrefix and executableSuffix bound the name of the executable of the application, sok-<host>.exe.
const (
	executablePrefix = "sok-"
	executableSuffix = ".exe"
)

// applicationExecutable is the executable of the application folder: the one file whose name begins with sok- and ends in .exe.
func applicationExecutable(folder string) (string, error) {
	entries, err := os.ReadDir(folder)
	if err != nil {
		return "", err
	}
	var found []string
	for _, entry := range entries {
		if name := entry.Name(); strings.HasPrefix(name, executablePrefix) && strings.HasSuffix(strings.ToLower(name), executableSuffix) {
			found = append(found, filepath.Join(folder, name))
		}
	}
	if len(found) != 1 {
		return "", fmt.Errorf("%s: the application folder holds %d executables sok-<host>.exe, not one", folder, len(found))
	}
	return found[0], nil
}

// OpenApplication starts the executable of the application folder with the arguments in a new process group without a console,
// with the standard input and output on NUL and the standard error of sok. A start without activation asks the first show of
// the window not to activate it through the startup information (STARTF_USESHOWWINDOW with SW_SHOWNOACTIVATE), so the active
// window stays active; a start with activation gives no show state. The SysProcAttr of the standard library sets no show state
// other than SW_HIDE, so the start calls CreateProcess with the startup information itself, and passes the process only the
// three handles of its standard streams through PROC_THREAD_ATTRIBUTE_HANDLE_LIST, as os/exec does. The application outlives
// sok, which ends after the update.
func (windows) OpenApplication(bundle string, arguments []string, activate bool) (err error) {
	executable, err := applicationExecutable(bundle)
	if err != nil {
		return err
	}
	null, err := os.OpenFile(os.DevNull, os.O_RDWR, 0)
	if err != nil {
		return err
	}
	defer null.Close()
	errorOutput := sys.Stderr
	if errorOutput == 0 || errorOutput == sys.InvalidHandle {
		// A sok without a standard error gives the application none either: its errors go to NUL.
		errorOutput = sys.Handle(null.Fd())
	}
	var streams [3]sys.Handle
	for index, handle := range []sys.Handle{sys.Handle(null.Fd()), sys.Handle(null.Fd()), errorOutput} {
		if err := sys.DuplicateHandle(sys.CurrentProcess(), handle, sys.CurrentProcess(), &streams[index], 0, true,
			sys.DUPLICATE_SAME_ACCESS); err != nil {
			return errors.Join(fmt.Errorf("start %s: the standard streams: %w", executable, err), closeHandles(streams[:index]))
		}
	}
	// A duplicate that fails to close stays open in sok, which ends after the start, and the failure is reported with the start.
	defer func() { err = errors.Join(err, closeHandles(streams[:])) }()
	attributes, err := sys.NewProcThreadAttributeList(1)
	if err != nil {
		return fmt.Errorf("start %s: %w", executable, err)
	}
	defer attributes.Delete()
	if err := attributes.Update(sys.PROC_THREAD_ATTRIBUTE_HANDLE_LIST, unsafe.Pointer(&streams[0]),
		uintptr(len(streams))*unsafe.Sizeof(streams[0])); err != nil {
		return fmt.Errorf("start %s: %w", executable, err)
	}
	startup := sys.StartupInfoEx{ProcThreadAttributeList: attributes.List()}
	startup.Cb = uint32(unsafe.Sizeof(startup))
	startup.Flags = sys.STARTF_USESTDHANDLES
	startup.StdInput, startup.StdOutput, startup.StdErr = streams[0], streams[1], streams[2]
	if !activate {
		startup.Flags |= sys.STARTF_USESHOWWINDOW
		startup.ShowWindow = sys.SW_SHOWNOACTIVATE
	}
	program, err := sys.UTF16PtrFromString(executable)
	if err != nil {
		return err
	}
	commandLine, err := sys.UTF16PtrFromString(sys.ComposeCommandLine(append([]string{executable}, arguments...)))
	if err != nil {
		return err
	}
	var process sys.ProcessInformation
	flags := uint32(sys.CREATE_NEW_PROCESS_GROUP | sys.DETACHED_PROCESS | sys.CREATE_UNICODE_ENVIRONMENT | sys.EXTENDED_STARTUPINFO_PRESENT)
	if err := sys.CreateProcess(program, commandLine, nil, nil, true, flags, nil, nil, &startup.StartupInfo, &process); err != nil {
		return fmt.Errorf("start %s: %w", executable, err)
	}
	return errors.Join(sys.CloseHandle(process.Thread), sys.CloseHandle(process.Process))
}

// closeHandles closes the handles that the start duplicated and returns the failure of each close.
func closeHandles(handles []sys.Handle) error {
	var failures []error
	for _, handle := range handles {
		if err := sys.CloseHandle(handle); err != nil {
			failures = append(failures, fmt.Errorf("close a standard stream of the application: %w", err))
		}
	}
	return errors.Join(failures...)
}
