// Command engine is the replay executable of the probe sidecar (docs/spec/replay.md#replay-executable) for the tests of the two
// command line tools, a program of every system that does what engine.sh does.
//
// It reads the sidecar events that the tool writes to its standard input. It counts the bytes of the output inputs it reads and
// prints, for each frame record, the count as the hash of that record: 64 decimal digits. The bytes of an input direct it, as the
// bytes of a program direct a real engine:
//
//	0bad  it writes "engine broke" to its standard error and ends with status 3.
//	0bee  it prints the line "nope", which is not a hash line.
//	0ba0  it prints no hash for this and every later frame record.
//
// It reads each line as text, as engine.sh does, so it judges the lines that the tool writes and not their JSON form.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run() error {
	output := bufio.NewWriter(os.Stdout)
	total, silent := 0, false
	lines := bufio.NewScanner(os.Stdin)
	lines.Buffer(make([]byte, 0, 64*1024), 16*1024*1024)
	for lines.Scan() {
		line := lines.Text()
		switch {
		case strings.Contains(line, `"event":"sidecar.probe.input"`):
			hex := after(line, `"hex":"`, `"`)
			switch hex {
			case "0bad":
				if err := output.Flush(); err != nil {
					return err
				}
				fmt.Fprintln(os.Stderr, "engine broke")
				os.Exit(3)
			case "0bee":
				fmt.Fprintln(output, "nope")
			case "0ba0":
				silent = true
			}
			total += len(hex) / 2
		case strings.Contains(line, `"class":"frame"`):
			if !silent {
				fmt.Fprintf(output, "{\"sequence\":%s,\"hash\":\"%064d\"}\n", after(line, `"sequence":`, ",}"), total)
			}
		}
	}
	if err := lines.Err(); err != nil {
		return fmt.Errorf("read the standard input: %w", err)
	}
	return output.Flush()
}

// after is the text of line after the first mark up to the first byte of end, or the rest of line when no byte of end follows.
func after(line, mark, end string) string {
	_, rest, _ := strings.Cut(line, mark)
	if index := strings.IndexAny(rest, end); index >= 0 {
		return rest[:index]
	}
	return rest
}
