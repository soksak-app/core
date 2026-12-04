//go:build windows

package windows

// The memory pressure owner of the process (docs/spec/hosts.md#memory-pressure) on Windows: the low and the high memory resource
// notifications of the system (CreateMemoryResourceNotification). The low one is signaled while the available physical memory is
// low and the high one while it is high, so a signaled low notification is the level critical, a signaled high one the level
// normal, and neither the level warn. A notification signals only the entry into its state, and no event reports its end, so the
// watch waits for the notifications that are not signaled at its level: normal ends at the low notification, critical at the
// high one, and warn at either.

import (
	"errors"
	"fmt"
	"os"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

var (
	procCreateMemoryResourceNotification = kernel32.NewProc("CreateMemoryResourceNotification")
	procQueryMemoryResourceNotification  = kernel32.NewProc("QueryMemoryResourceNotification")
)

// The notification types of CreateMemoryResourceNotification (MEMORY_RESOURCE_NOTIFICATION_TYPE).
const (
	lowMemoryResourceNotification  = 0
	highMemoryResourceNotification = 1
)

// memoryLevel returns the level of the states of the low and the high notification.
func memoryLevel(low, high bool) string {
	switch {
	case low:
		return "critical"
	case high:
		return "normal"
	default:
		return "warn"
	}
}

// memoryWaits returns which notifications end level: the ones that are not signaled while level holds.
func memoryWaits(level string) (low, high bool) {
	return level != "critical", level != "normal"
}

// memoryNotifications are the low and the high notification of the system.
type memoryNotifications struct{ low, high sys.Handle }

func (n memoryNotifications) close() {
	for _, handle := range []sys.Handle{n.low, n.high} {
		if handle == 0 {
			continue
		}
		if err := sys.CloseHandle(handle); err != nil {
			fmt.Fprintf(os.Stderr, "memory pressure: CloseHandle: %v\n", err)
		}
	}
}

func createMemoryNotification(kind uintptr, name string) (sys.Handle, error) {
	handle, _, err := procCreateMemoryResourceNotification.Call(kind)
	if handle == 0 {
		return 0, fmt.Errorf("memory pressure: CreateMemoryResourceNotification of the %s notification: %w", name, err)
	}
	return sys.Handle(handle), nil
}

func signaledMemoryNotification(handle sys.Handle, name string) (bool, error) {
	var state int32
	if ok, _, err := procQueryMemoryResourceNotification.Call(uintptr(handle), uintptr(unsafe.Pointer(&state))); ok == 0 {
		return false, fmt.Errorf("memory pressure: QueryMemoryResourceNotification of the %s notification: %w", name, err)
	}
	return state != 0, nil
}

// openMemoryNotifications creates the two notifications and returns the level of their states.
func openMemoryNotifications() (memoryNotifications, string, error) {
	var notifications memoryNotifications
	var err error
	if notifications.low, err = createMemoryNotification(lowMemoryResourceNotification, "low"); err != nil {
		return memoryNotifications{}, "", err
	}
	if notifications.high, err = createMemoryNotification(highMemoryResourceNotification, "high"); err != nil {
		notifications.close()
		return memoryNotifications{}, "", err
	}
	low, err := signaledMemoryNotification(notifications.low, "low")
	if err != nil {
		notifications.close()
		return memoryNotifications{}, "", err
	}
	high, err := signaledMemoryNotification(notifications.high, "high")
	if err != nil {
		notifications.close()
		return memoryNotifications{}, "", err
	}
	return notifications, memoryLevel(low, high), nil
}

// watch waits for the notifications that end each level and gives each new level to receive on the UI thread. A failed wait ends
// the watch with an error record, because no level can be observed after it.
func (n memoryNotifications) watch(level string, receive func(level string)) {
	for {
		var handles []sys.Handle
		var levels []string
		low, high := memoryWaits(level)
		if low {
			handles, levels = append(handles, n.low), append(levels, "critical")
		}
		if high {
			handles, levels = append(handles, n.high), append(levels, "normal")
		}
		signaled, err := sys.WaitForMultipleObjects(handles, false, sys.INFINITE)
		if err != nil {
			fmt.Fprintf(os.Stderr, "memory pressure: WaitForMultipleObjects: %v\n", err)
			return
		}
		level = levels[signaled-sys.WAIT_OBJECT_0]
		observed := level
		if err := post(func() { receive(observed) }); err != nil {
			fmt.Fprintf(os.Stderr, "memory pressure: level %s: %v\n", observed, err)
		}
	}
}

// memoryPressureSource is the level in force and the reports of the source. The UI thread owns it.
type memoryPressureSource struct {
	report func(level string, seq uint64)
	level  string
	seq    uint64
}

// memoryPressure is the one source of the process.
var memoryPressure = memoryPressureSource{level: "normal"}

// start keeps report for the source. A second source is refused.
func (s *memoryPressureSource) start(report func(level string, seq uint64)) error {
	if s.report != nil {
		return errors.New("the memory pressure source is already started")
	}
	s.report = report
	return nil
}

// receive reports level with the next seq when it is not the level in force.
func (s *memoryPressureSource) receive(level string) {
	if level == s.level {
		return
	}
	s.level = level
	s.seq++
	s.report(level, s.seq)
}

// inject delivers a level of the contract as the notifications deliver it.
func (s *memoryPressureSource) inject(level string) error {
	if s.report == nil || (level != "normal" && level != "warn" && level != "critical") {
		return errors.New("the memory pressure source did not accept the level " + level)
	}
	s.receive(level)
	return nil
}

// OnMemoryPressure starts the source of the process; report runs on the UI thread with each change of level. The level of the
// notifications at the start is a change when it is not normal, the level that the source assumes before its first report, as
// on the other systems.
func (implementation) OnMemoryPressure(report func(level string, seq uint64)) error {
	if err := memoryPressure.start(report); err != nil {
		return err
	}
	notifications, level, err := openMemoryNotifications()
	if err != nil {
		memoryPressure.report = nil
		return fmt.Errorf("failed to start the memory pressure source: %w", err)
	}
	memoryPressure.receive(level)
	routine.Go("memory-pressure", func() {
		defer notifications.close()
		notifications.watch(level, memoryPressure.receive)
	})
	return nil
}

// InjectMemoryPressure delivers level as the memory pressure source delivers it.
func (implementation) InjectMemoryPressure(level string) error {
	return memoryPressure.inject(level)
}
