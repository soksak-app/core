//go:build windows

package windows

// The application appearance owner of the process (docs/spec/hosts.md#application-appearance) on Windows: the setting
// AppsUseLightTheme of the personalization of the user, which Windows applies to the applications as their light or dark mode.
// The watch asks the registry for a notification of each change of a value of the personalization key (RegNotifyChangeKeyValue)
// and reads the setting again after each one.

import (
	"errors"
	"fmt"
	"runtime"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// personalizeKey is the personalization key of the current user that holds AppsUseLightTheme.
const personalizeKey = `Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`

// darkOfLightTheme returns the dark flag of the value of AppsUseLightTheme that a read returned with readErr: 0 is the dark
// mode and 1 the light mode.
func darkOfLightTheme(value uint64, readErr error) (bool, error) {
	switch {
	case errors.Is(readErr, registry.ErrNotExist):
		// default: a user who never chose a mode has no setting, and Windows shows the applications in the light mode then.
		return false, nil
	case readErr != nil:
		return false, fmt.Errorf(`application appearance: AppsUseLightTheme of HKCU\%s: %w`, personalizeKey, readErr)
	case value == 0:
		return true, nil
	case value == 1:
		return false, nil
	default:
		return false, fmt.Errorf(`application appearance: AppsUseLightTheme of HKCU\%s holds %d, not 0 or 1`, personalizeKey, value)
	}
}

// readDark reads the dark flag from key, a personalization key opened with QUERY_VALUE.
func readDark(key registry.Key) (bool, error) {
	value, _, err := key.GetIntegerValue("AppsUseLightTheme")
	return darkOfLightTheme(value, err)
}

// ApplicationAppearanceDark returns whether the applications of the user are in the dark mode.
func (implementation) ApplicationAppearanceDark() (bool, error) {
	key, err := registry.OpenKey(registry.CURRENT_USER, personalizeKey, registry.QUERY_VALUE)
	if errors.Is(err, registry.ErrNotExist) {
		return darkOfLightTheme(0, err)
	}
	if err != nil {
		return false, fmt.Errorf(`application appearance: HKCU\%s: %w`, personalizeKey, err)
	}
	defer closeKey(key)
	return readDark(key)
}

// closeKey closes key and writes a failure to the standard error, because the read of the key has its answer already.
func closeKey(key registry.Key) {
	if err := key.Close(); err != nil {
		logError("application appearance", fmt.Sprintf("close the key: %v", err))
	}
}

// appearanceWatch is the dark flag that the watch reported last and the function that receives each change. The UI thread owns
// it.
type appearanceWatch struct {
	dark    bool
	changed func(dark bool)
}

// read gives dark to changed when it differs from the flag reported last.
func (w *appearanceWatch) read(dark bool) {
	if dark == w.dark {
		return
	}
	w.dark = dark
	w.changed(dark)
}

// appearance tells whether the one watch of the process started.
var appearance struct {
	mu      sync.Mutex
	watched bool
}

// WatchAppearance starts the watch; changed runs on the UI thread with the dark flag of each change. The watch does not report
// the flag at its start. The registration of a notification belongs to the thread that made it, so the watch runs on a thread of
// its own that it keeps for its whole life.
func (implementation) WatchAppearance(changed func(dark bool)) error {
	appearance.mu.Lock()
	defer appearance.mu.Unlock()
	if appearance.watched {
		return errors.New("the application appearance is already watched")
	}
	started := make(chan error, 1)
	routine.Go("appearance-watch", func() {
		runtime.LockOSThread()
		watchAppearance(changed, started)
	})
	if err := <-started; err != nil {
		return err
	}
	appearance.watched = true
	return nil
}

// watchAppearance registers the notification, reads the flag of the start, answers started and then reads the flag after each
// notification. The notification is registered again before each read, so a change during the read signals the next wait.
func watchAppearance(changed func(dark bool), started chan<- error) {
	key, err := registry.OpenKey(registry.CURRENT_USER, personalizeKey, registry.QUERY_VALUE|registry.NOTIFY)
	if err != nil {
		started <- fmt.Errorf(`application appearance: HKCU\%s: %w`, personalizeKey, err)
		return
	}
	defer closeKey(key)
	event, err := sys.CreateEvent(nil, 0, 0, nil)
	if err != nil {
		started <- fmt.Errorf("application appearance: CreateEvent: %w", err)
		return
	}
	defer func() {
		if err := sys.CloseHandle(event); err != nil {
			logError("application appearance", fmt.Sprintf("CloseHandle: %v", err))
		}
	}()
	notify := func() error {
		if err := sys.RegNotifyChangeKeyValue(sys.Handle(key), false, sys.REG_NOTIFY_CHANGE_LAST_SET, event, true); err != nil {
			return fmt.Errorf(`application appearance: RegNotifyChangeKeyValue of HKCU\%s: %w`, personalizeKey, err)
		}
		return nil
	}
	if err := notify(); err != nil {
		started <- err
		return
	}
	dark, err := readDark(key)
	if err != nil {
		started <- err
		return
	}
	started <- nil
	watch := appearanceWatch{dark: dark, changed: changed}
	for {
		if _, err := sys.WaitForSingleObject(event, sys.INFINITE); err != nil {
			logError("application appearance", fmt.Sprintf("WaitForSingleObject: %v", err))
			return
		}
		if err := notify(); err != nil {
			logError("application appearance", fmt.Sprint(err))
			return
		}
		dark, err := readDark(key)
		if err != nil {
			logError("application appearance", fmt.Sprint(err))
			continue
		}
		if err := post(func() { watch.read(dark) }); err != nil {
			logError("application appearance", fmt.Sprint(err))
		}
	}
}
