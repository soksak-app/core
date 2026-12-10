package host

// The data files of a plugin (docs/spec/native-surfaces.md#data-files): append-only files in files/ of the data folder of the plugin, which
// a view appends to, reads a byte range of and removes through its view calls. The host runs the operations of one file one after the
// other, so two appends never interleave and a read never sees a part of an append.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"sync"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// dataFileName is the form of the name of a data file: no name leaves the folder files/.
var dataFileName = regexp.MustCompile(`^[a-z0-9][a-z0-9._-]{0,127}$`)

// dataFileReadMaxBytes is the longest range of a read: the bound of the kept output of a program run, since one reply carries no more than a
// run (docs/spec/native-surfaces.md#program-runs).
const dataFileReadMaxBytes = programOutputMaxBytes

// dataFileLocks holds one lock for each data file path, which each operation of that file holds.
var dataFileLocks sync.Map

func dataFileLock(path string) *sync.Mutex {
	// silent: the second result tells whether the lock existed, and both answers hold the one lock of the path.
	lock, _ := dataFileLocks.LoadOrStore(path, &sync.Mutex{})
	return lock.(*sync.Mutex)
}

// DataFileRequest names a data file of the plugin of a view surface.
type DataFileRequest struct {
	Surface string `json:"surface"`
	Name    string `json:"name"`
}

// DataFileAppendRequest appends text to a data file of the plugin of a view surface.
type DataFileAppendRequest struct {
	Surface string `json:"surface"`
	Name    string `json:"name"`
	Text    string `json:"text"`
}

// DataFileReadRequest reads the bytes from From up to To of a data file of the plugin of a view surface.
type DataFileReadRequest struct {
	Surface string `json:"surface"`
	Name    string `json:"name"`
	From    int64  `json:"from"`
	To      int64  `json:"to"`
}

// DataFileAppendReply is the answer of dataFileAppend: the byte offset at which the text starts and the size of the file after it.
type DataFileAppendReply struct {
	Offset int64 `json:"offset"`
	Size   int64 `json:"size"`
}

// DataFileReadReply is the answer of dataFileRead: the bytes of the range as text and the size of the file when it read them.
type DataFileReadReply struct {
	Text string `json:"text"`
	Size int64  `json:"size"`
}

// dataFileOf is the path of the data file name of plugin; it refuses a plugin that is not a plugin identifier and a name that is not a file
// name.
func dataFileOf(configDir, plugin, name string) (string, error) {
	if !accountPluginIdentifier.MatchString(plugin) {
		return "", fmt.Errorf("data file: plugin %s is not a plugin identifier", plugin)
	}
	if !dataFileName.MatchString(name) {
		return "", fmt.Errorf("data file %s is not a file name", name)
	}
	return filepath.Join(configDir, "plugin-data", plugin, "files", name), nil
}

// DataFileAppend appends text to the data file name of plugin, which it creates with mode 0600 in files/ of mode 0700 at the first append.
func DataFileAppend(configDir, plugin, name, text string) (DataFileAppendReply, error) {
	path, err := dataFileOf(configDir, plugin, name)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	lock := dataFileLock(path)
	lock.Lock()
	defer lock.Unlock()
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

// DataFileRead reads the bytes from from up to to of the data file name of plugin; a file that does not exist has the size 0.
func DataFileRead(configDir, plugin, name string, from, to int64) (DataFileReadReply, error) {
	path, err := dataFileOf(configDir, plugin, name)
	if err != nil {
		return DataFileReadReply{}, err
	}
	lock := dataFileLock(path)
	lock.Lock()
	defer lock.Unlock()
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

// DataFileRemove removes the data file name of plugin after the operations of the file that started before it; a file that does not exist
// changes nothing.
func DataFileRemove(configDir, plugin, name string) error {
	path, err := dataFileOf(configDir, plugin, name)
	if err != nil {
		return err
	}
	lock := dataFileLock(path)
	lock.Lock()
	defer lock.Unlock()
	if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf("data file %s: %w", name, err)
	}
	return nil
}

// dataFilePlugin is the plugin of the view of surface, which owns the data files that the view names. It runs on the main thread, which owns
// the lifecycle record.
func (s *Surfaces) dataFilePlugin(surface string) (string, error) {
	spec := s.viewRecords().specs[surface]
	if spec == nil {
		return "", fmt.Errorf("data file: surface %s has no view", surface)
	}
	return spec.plugin, nil
}

// dataFileCall resolves the configuration directory and the plugin of the view surface of a data file call.
func (h *Host) dataFileCall(ctx context.Context, surface string) (string, string, error) {
	s, err := h.surface(ctx)
	if err != nil {
		return "", "", err
	}
	plugin, err := mainThreadResult(func() (string, error) { return s.dataFilePlugin(surface) })
	if err != nil {
		return "", "", err
	}
	return s.sidecars.configDir, plugin, nil
}

// DataFileAppend appends the text of a view call to a data file of the plugin of its surface.
func (h *Host) DataFileAppend(ctx context.Context, reqJSON json.RawMessage) (DataFileAppendReply, error) {
	req, err := argument[DataFileAppendRequest]("request", reqJSON)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	config, plugin, err := h.dataFileCall(ctx, req.Surface)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	return DataFileAppend(config, plugin, req.Name, req.Text)
}

// DataFileRead reads the range of a view call of a data file of the plugin of its surface.
func (h *Host) DataFileRead(ctx context.Context, reqJSON json.RawMessage) (DataFileReadReply, error) {
	req, err := argument[DataFileReadRequest]("request", reqJSON)
	if err != nil {
		return DataFileReadReply{}, err
	}
	config, plugin, err := h.dataFileCall(ctx, req.Surface)
	if err != nil {
		return DataFileReadReply{}, err
	}
	return DataFileRead(config, plugin, req.Name, req.From, req.To)
}

// DataFileRemove removes a data file of the plugin of the surface of a view call.
func (h *Host) DataFileRemove(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[DataFileRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	config, plugin, err := h.dataFileCall(ctx, req.Surface)
	if err != nil {
		return err
	}
	return DataFileRemove(config, plugin, req.Name)
}
