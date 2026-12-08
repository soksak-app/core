//go:build diagnostics

package host

import (
	"path/filepath"
	"strings"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// The sample does not end while the writer of the FIFO that the fault point names holds it, and ends when the writer closes it
// (docs/operations/examples.md#test-kinds).
// contract: diagnostics.stall-fault.sample-holds-until-the-writer-closes
func TestASampleHoldsUntilTheWriterOfTheFaultPointClosesIt(t *testing.T) {
	fifo, err := testplatform.NewFifo(t.TempDir(), "sample")
	if err != nil {
		t.Fatal(err)
	}
	t.Setenv(faultStallSample, fifo.Path())
	ended := make(chan error, 1)
	go func() { ended <- stallSampleFault() }()
	// The open returns once the sample opened the FIFO for its read.
	writer, err := fifo.OpenWriter()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := writer.WriteString("held"); err != nil {
		t.Fatal(err)
	}
	select {
	case err := <-ended:
		t.Fatalf("the sample ended with %v while the writer held the fault point", err)
	default:
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	if err := <-ended; err != nil {
		t.Fatalf("the sample ended with %v after the writer closed the fault point", err)
	}
}

// A fault point that names no file fails the sample with the name of the point, and a process without the point samples at once.
// contract: diagnostics.stall-fault.point-without-a-file-fails-the-sample
func TestAFaultPointThatNamesNoFileFailsTheSampleWithItsName(t *testing.T) {
	t.Setenv(faultStallSample, "")
	if err := stallSampleFault(); err != nil {
		t.Fatalf("a sample without the point failed with %v", err)
	}
	t.Setenv(faultStallSample, filepath.Join(t.TempDir(), "missing"))
	if err := stallSampleFault(); err == nil || !strings.HasPrefix(err.Error(), faultStallSample+": ") {
		t.Fatalf("a sample of a missing file answered %v, want an error that names %s", err, faultStallSample)
	}
}
