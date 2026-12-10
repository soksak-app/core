package host

// The data files of a plugin (docs/spec/native-surfaces.md#data-files): append-only files in files/ of the data folder of the plugin, which
// a view appends to, reads a byte range of and removes through its view calls. The host runs the operations of one file one after the
// other, so two appends never interleave and a read never sees a part of an append.

import (
	"context"
	"encoding/json"
	"fmt"
	"path/filepath"
	"regexp"
	"sync"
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

// DataFileRequest names a data file of the plugin of a view surface, or with Tab a tab file of the surface.
type DataFileRequest struct {
	Surface string `json:"surface"`
	Name    string `json:"name"`
	Tab     bool   `json:"tab,omitempty"`
}

// DataFileAppendRequest appends text to a data file of the plugin of a view surface, or with Tab to a tab file of the surface.
type DataFileAppendRequest struct {
	DataFileRequest
	Text string `json:"text"`
}

// DataFileReadRequest reads the bytes from From up to To of a data file of the plugin of a view surface, or with Tab of a tab file of the
// surface.
type DataFileReadRequest struct {
	DataFileRequest
	From int64 `json:"from"`
	To   int64 `json:"to"`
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
	return appendDataFile(path, name, text)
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
	return readDataFile(path, name, from, to)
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
	return removeDataFile(path, name)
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

// dataFileCall resolves the configuration directory and, for a file of the plugin, the plugin of the view surface of a data file call. A tab
// file needs no plugin, so a tab file of a spec surface, which has no view, is served too (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
func (h *Host) dataFileCall(ctx context.Context, req DataFileRequest) (string, string, error) {
	s, err := h.surface(ctx)
	if err != nil {
		return "", "", err
	}
	if req.Tab {
		return s.sidecars.configDir, "", nil
	}
	plugin, err := mainThreadResult(func() (string, error) { return s.dataFilePlugin(req.Surface) })
	if err != nil {
		return "", "", err
	}
	return s.sidecars.configDir, plugin, nil
}

// DataFileAppend appends the text of a view call to a data file of the plugin of its surface, or to a tab file of the surface.
func (h *Host) DataFileAppend(ctx context.Context, reqJSON json.RawMessage) (DataFileAppendReply, error) {
	req, err := argument[DataFileAppendRequest]("request", reqJSON)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	config, plugin, err := h.dataFileCall(ctx, req.DataFileRequest)
	if err != nil {
		return DataFileAppendReply{}, err
	}
	if req.Tab {
		return TabFileAppend(config, req.Surface, req.Name, req.Text)
	}
	return DataFileAppend(config, plugin, req.Name, req.Text)
}

// DataFileRead reads the range of a view call of a data file of the plugin of its surface, or of a tab file of the surface.
func (h *Host) DataFileRead(ctx context.Context, reqJSON json.RawMessage) (DataFileReadReply, error) {
	req, err := argument[DataFileReadRequest]("request", reqJSON)
	if err != nil {
		return DataFileReadReply{}, err
	}
	config, plugin, err := h.dataFileCall(ctx, req.DataFileRequest)
	if err != nil {
		return DataFileReadReply{}, err
	}
	if req.Tab {
		return TabFileRead(config, req.Surface, req.Name, req.From, req.To)
	}
	return DataFileRead(config, plugin, req.Name, req.From, req.To)
}

// DataFileRemove removes a data file of the plugin of the surface of a view call, or a tab file of the surface.
func (h *Host) DataFileRemove(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[DataFileRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	config, plugin, err := h.dataFileCall(ctx, req)
	if err != nil {
		return err
	}
	if req.Tab {
		return TabFileRemove(config, req.Surface, req.Name)
	}
	return DataFileRemove(config, plugin, req.Name)
}
