package host

import (
	"context"
	"testing"
)

// contract: program.run.window-reload-ends-the-run
// A reload of the window ends the views of its surfaces, so each open run of a view ends with process-ended, as at the end of the view
// process, and the view that the reloaded page creates on the surface opens as many runs as before (docs/spec/native-surfaces.md#program-runs).
func TestAWindowReloadEndsTheOpenRunsOfItsViews(t *testing.T) {
	probe := newViewProbe(t, Theme{Scheme: "dark", Tokens: map[string]string{"surface": "#101010"}})
	s := probe.s
	// The runs that the test leaves open end with the test, so no program outlives it.
	t.Cleanup(func() { s.programs.endAll(ProgramWindowClosed) })
	contexts := make([]context.Context, 0, programRunsPerSurface)
	outcomes := make(chan ProgramOutcome, programRunsPerSurface)
	for id := uint64(1); id <= programRunsPerSurface; id++ {
		// Each run is held as ProgramRun holds it: open from its begin until its program is reaped.
		runContext, cancel := context.WithCancelCause(context.Background())
		if err := s.programs.begin("probe-surface", id, cancel); err != nil {
			t.Fatalf("run %d before the reload was refused: %v", id, err)
		}
		contexts = append(contexts, runContext)
		started := make(chan struct{})
		directory := t.TempDir()
		program := childProgram(t)
		go func() {
			outcome, _ := RunProgram(runContext, ProgramRun{
				Name: "hold", Program: program, Directory: directory, Environment: childEnvironment("sleeper", programRunEnvironment...),
				OnStart: func(int) { close(started) },
			})
			// The outcome is sent after the run is removed, as ProgramRun removes it before it answers.
			s.programs.finish(programRunKey{surface: "probe-surface", id: id})
			outcomes <- outcome
		}()
		<-started
	}

	reloadSurfaceDocumentsOf(t, probe)

	// The reload ends the runs before it returns, so the cause of each run is set when the reload has run.
	for index, runContext := range contexts {
		if cause := context.Cause(runContext); cause != ProgramProcessEnded {
			t.Fatalf("run %d after the reload of the window has the cause %v, want %v", index+1, cause, ProgramProcessEnded)
		}
	}
	for range contexts {
		if outcome := <-outcomes; outcome.Result != string(ProgramProcessEnded) {
			t.Fatalf("a run ended by the reload of the window has the result %q, want %q", outcome.Result, ProgramProcessEnded)
		}
	}
	// The view of the reloaded page starts its runs again, with the identifiers of its own calls.
	for id := uint64(1); id <= programRunsPerSurface; id++ {
		_, cancel := context.WithCancelCause(context.Background())
		if err := s.programs.begin("probe-surface", id, cancel); err != nil {
			t.Fatalf("run %d of the view after the reload was refused: %v", id, err)
		}
	}
}
