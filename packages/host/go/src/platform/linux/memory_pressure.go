//go:build linux

package linux

// The memory pressure owner of the process (docs/spec/hosts.md#memory-pressure), the memory pressure source of the native library
// (host_api_memory_pressure.h). Each report arrives through the host callback memory_pressure.

import "errors"

var (
	startMemoryPressure        func() bool
	mainSpMemoryPressureInject func(level string) bool
)

func init() {
	bind("startMemoryPressure", &startMemoryPressure)
	bind("main_sp_memory_pressure_inject", &mainSpMemoryPressureInject)
}

// memoryPressureReport is the function that each report of the memory pressure source calls.
var memoryPressureReport func(level string, seq uint64)

// memoryPressureReported is the callback memory_pressure.
func memoryPressureReported(level *byte, seq uint64) {
	if memoryPressureReport == nil {
		panic("native callback memory_pressure arrived before the start of the memory pressure source")
	}
	memoryPressureReport(goString(level), seq)
}

// OnMemoryPressure starts the source of the process; report runs on the main thread with each report. The function is set
// before the start, because the library reports on the main thread, and a refused start removes it. The library keeps one
// source for the process: a start while it runs is answered by the refusal of the library, as on macOS, and the running source
// keeps its function.
func (implementation) OnMemoryPressure(report func(level string, seq uint64)) error {
	if memoryPressureReport != nil {
		if startMemoryPressure() {
			return errors.New("the memory pressure library started a second source")
		}
		return errors.New("failed to start the memory pressure source")
	}
	memoryPressureReport = report
	if !startMemoryPressure() {
		memoryPressureReport = nil
		return errors.New("failed to start the memory pressure source")
	}
	return nil
}

// InjectMemoryPressure delivers level as the memory pressure source delivers it.
func (implementation) InjectMemoryPressure(level string) error {
	if err := withoutNul("memory pressure: the level", level); err != nil {
		return err
	}
	if !mainSpMemoryPressureInject(level) {
		return errors.New("the memory pressure source did not accept the level " + level)
	}
	return nil
}
