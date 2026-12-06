package tests

// The Go package runs the contract cases of the file watch library against its real backend (docs/spec/file-watch.md#cases).

import (
	"strconv"
	"testing"

	"github.com/soksak-app/core/packages/watch/go/cases"
	watch "github.com/soksak-app/core/packages/watch/go/src"
)

type libraryBackend struct {
	watcher *watch.Watcher
}

func newLibrary(t *testing.T) cases.NewBackend {
	return func(changed func(string)) (cases.Backend, error) {
		watcher, err := watch.New(func(_ string, fn func()) { go fn() }, func(id watch.Watch) { changed(strconv.FormatUint(uint64(id), 10)) }, func(err error) { t.Errorf("watcher error: %v", err) })
		if err != nil {
			return nil, err
		}
		return libraryBackend{watcher: watcher}, nil
	}
}

func (b libraryBackend) Watch(paths []string, recursive bool) (string, error) {
	id, err := b.watcher.Watch(paths, recursive)
	return strconv.FormatUint(uint64(id), 10), err
}

func (b libraryBackend) Unwatch(id string) error {
	value, err := strconv.ParseUint(id, 10, 64)
	if err != nil {
		return err
	}
	return b.watcher.Unwatch(watch.Watch(value))
}

func (b libraryBackend) Held() ([]string, error) { return b.watcher.Held(), nil }

func (b libraryBackend) Close() error { return b.watcher.Close() }

// contract: file-watch.library.passes-the-cases
func TestTheFileWatchLibraryPassesTheContractCases(t *testing.T) {
	cases.RunCases(t, newLibrary(t))
}
