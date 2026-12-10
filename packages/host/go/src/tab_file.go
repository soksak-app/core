package host

// The tab files of a view surface (docs/spec/native-surfaces.md#data-files): data files that live as long as the tab state of their surface,
// in tab-files/<surface name>/ of the configuration directory, which core removes on the paths that remove the entry of the surface from
// tab-state.json (docs/spec/projects.md#persistence). The operations of the files of one surface and the removal and the move of its folder
// run one after the other, so a folder is removed or moved after the operations of its files that started before it.

import (
	"errors"
	"fmt"
	"io/fs"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The forms of the ids of the surfaces that keep a tab state (docs/spec/native-surfaces.md#data-files): a tab id, a section surface id
// <space>/<sidebar>/<plugin>.<name>, a tab overlay id overlay/<tab>/<plugin>.<id> and a modal id dialog/<window>/<plugin>/@modal-<n>.
var (
	tabFileTab     = regexp.MustCompile(`^[a-z0-9][a-z0-9-]*$`)
	tabFileSection = regexp.MustCompile(`^([a-z0-9][a-z0-9-]*)/(left|right|top|bottom|[a-z0-9][a-z0-9-]*:(?:left|right|top|bottom))/[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$`)
	tabFileOverlay = regexp.MustCompile(`^overlay/([a-z0-9][a-z0-9-]*)/[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$`)
	tabFileModal   = regexp.MustCompile(`^dialog/[a-z0-9][a-z0-9-]*/[a-z][a-z0-9-]*/@modal-[1-9][0-9]*$`)
)

// keepsTabState tells whether surface has the form of the id of a surface with a tab state. No space has the id overlay, dialog or service,
// so a section surface id never starts with them.
func keepsTabState(surface string) bool {
	if tabFileTab.MatchString(surface) || tabFileOverlay.MatchString(surface) || tabFileModal.MatchString(surface) {
		return true
	}
	match := tabFileSection.FindStringSubmatch(surface)
	return match != nil && match[1] != "overlay" && match[1] != "dialog" && match[1] != "service"
}

// tabFilesFolder is the folder tab-files/<surface name> of surface, <surface name> being the RFC 3986 percent-encoding of the id, as the
// name of a tab session file.
func tabFilesFolder(configDir, surface string) string {
	return filepath.Join(configDir, "tab-files", tabSessionName(surface))
}

// tabFileOf is the path of the tab file name of surface; it refuses a surface without a tab state and a name that is not a file name.
func tabFileOf(configDir, surface, name string) (string, error) {
	if !keepsTabState(surface) {
		return "", fmt.Errorf("data file %s: surface %s keeps no tab state", name, surface)
	}
	if !dataFileName.MatchString(name) {
		return "", fmt.Errorf("data file %s is not a file name", name)
	}
	return filepath.Join(tabFilesFolder(configDir, surface), name), nil
}

// TabFileAppend appends text to the tab file name of surface and answers {offset, size}; the first append creates tab-files/ and the folder
// of the surface with mode 0700 and the file with mode 0600.
func TabFileAppend(configDir, surface, name, text string) (DataFileAppendReply, error) {
	path, err := tabFileOf(configDir, surface, name)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	lock := dataFileLock(filepath.Dir(path))
	lock.Lock()
	defer lock.Unlock()
	return appendDataFile(path, name, text)
}

// TabFileRead reads the bytes from from up to to of the tab file name of surface and answers {text, size}; a file that does not exist has
// the size 0.
func TabFileRead(configDir, surface, name string, from, to int64) (DataFileReadReply, error) {
	path, err := tabFileOf(configDir, surface, name)
	if err != nil {
		return DataFileReadReply{}, err
	}
	lock := dataFileLock(filepath.Dir(path))
	lock.Lock()
	defer lock.Unlock()
	return readDataFile(path, name, from, to)
}

// TabFileRemove removes the tab file name of surface; a file that does not exist changes nothing.
func TabFileRemove(configDir, surface, name string) error {
	path, err := tabFileOf(configDir, surface, name)
	if err != nil {
		return err
	}
	lock := dataFileLock(filepath.Dir(path))
	lock.Lock()
	defer lock.Unlock()
	return removeDataFile(path, name)
}

// listTabFiles lists the surfaces that have a folder in tab-files/, in name order, and [] without the folder; a folder whose name is not
// the encoded name of the id of a surface with a tab state is refused.
func listTabFiles(configDir string) (any, error) {
	entries, err := os.ReadDir(filepath.Join(configDir, "tab-files"))
	if errors.Is(err, fs.ErrNotExist) {
		return []string{}, nil
	}
	if err != nil {
		return nil, err
	}
	surfaces := []string{}
	for _, entry := range entries {
		// url.PathUnescape decodes %XX and keeps "+", so a name that is not the encoding of its id fails the comparison.
		surface, err := url.PathUnescape(entry.Name())
		if !entry.IsDir() || err != nil || !keepsTabState(surface) || tabSessionName(surface) != entry.Name() {
			return nil, fmt.Errorf("tab-files/%s does not name a surface with a tab state", entry.Name())
		}
		surfaces = append(surfaces, surface)
	}
	sort.Strings(surfaces)
	return surfaces, nil
}

// removeTabFiles removes the folder of surface with its files after the operations of its files that started before it; a surface without
// a folder changes nothing.
func removeTabFiles(configDir, surface string) error {
	if surface == "" {
		return errors.New("tab files remove requires a tab")
	}
	folder := tabFilesFolder(configDir, surface)
	lock := dataFileLock(folder)
	lock.Lock()
	defer lock.Unlock()
	return os.RemoveAll(folder)
}

// moveTabFiles moves the folder of surface to the folder of to, as core.modal.place moves the files of a modal to its new tab; a surface
// without a folder changes nothing, and a to that has a folder is refused and changes nothing.
func moveTabFiles(configDir, surface, to string) error {
	if surface == "" || to == "" {
		return errors.New("tab files move requires a tab and a to")
	}
	if !keepsTabState(to) {
		return fmt.Errorf("tab files of %s: surface %s keeps no tab state", surface, to)
	}
	from, target := tabFilesFolder(configDir, surface), tabFilesFolder(configDir, to)
	// The two locks are taken in the order of the paths, so two moves between the same folders never wait for each other.
	first, second := from, target
	if strings.Compare(first, second) > 0 {
		first, second = second, first
	}
	for _, folder := range slices.Compact([]string{first, second}) {
		lock := dataFileLock(folder)
		lock.Lock()
		defer lock.Unlock()
	}
	if _, err := os.Stat(from); errors.Is(err, fs.ErrNotExist) {
		return nil
	} else if err != nil {
		return err
	}
	if _, err := os.Lstat(target); err == nil {
		return fmt.Errorf("tab files of %s exist", to)
	} else if !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	return os.Rename(from, target)
}

// appendDataFile appends text to the file at path, which it creates with mode 0600 in folders of mode 0700, and answers {offset, size};
// the caller holds the lock of the file.
func appendDataFile(path, name, text string) (DataFileAppendReply, error) {
	system, err := platform.Current()
	if err != nil {
		return DataFileAppendReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	if err := system.CreatePrivateDirectories(filepath.Dir(path)); err != nil {
		return DataFileAppendReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	file, err := system.AppendPrivateFile(path)
	if err != nil {
		return DataFileAppendReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil {
		return DataFileAppendReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	offset := info.Size()
	if _, err := file.WriteString(text); err != nil {
		return DataFileAppendReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	return DataFileAppendReply{Offset: offset, Size: offset + int64(len(text))}, nil
}

// readDataFile reads the bytes from from up to to of the file at path and answers {text, size}; a file that does not exist has the size 0.
// The caller holds the lock of the file.
func readDataFile(path, name string, from, to int64) (DataFileReadReply, error) {
	file, err := os.Open(path)
	if errors.Is(err, fs.ErrNotExist) {
		file = nil
	} else if err != nil {
		return DataFileReadReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	var size int64
	if file != nil {
		defer file.Close()
		info, err := file.Stat()
		if err != nil {
			return DataFileReadReply{}, fmt.Errorf("data file %s: %w", name, err)
		}
		size = info.Size()
	}
	if from < 0 || from > to || to > size {
		return DataFileReadReply{}, fmt.Errorf("data file %s: range %d to %d is outside 0 to %d", name, from, to, size)
	}
	if to-from > dataFileReadMaxBytes {
		return DataFileReadReply{}, fmt.Errorf("data file %s: range %d to %d is longer than %d bytes", name, from, to, dataFileReadMaxBytes)
	}
	if from == to {
		return DataFileReadReply{Text: "", Size: size}, nil
	}
	bytes := make([]byte, to-from)
	if _, err := file.ReadAt(bytes, from); err != nil {
		return DataFileReadReply{}, fmt.Errorf("data file %s: %w", name, err)
	}
	if !utf8.Valid(bytes) {
		return DataFileReadReply{}, fmt.Errorf("data file %s: bytes %d to %d are not UTF-8", name, from, to)
	}
	return DataFileReadReply{Text: string(bytes), Size: size}, nil
}

// removeDataFile removes the file at path; a file that does not exist changes nothing. The caller holds the lock of the file.
func removeDataFile(path, name string) error {
	if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf("data file %s: %w", name, err)
	}
	return nil
}
