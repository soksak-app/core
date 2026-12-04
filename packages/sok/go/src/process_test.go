package sok

import (
	"bytes"
	"errors"
	"strings"
	"testing"
)

// A process command written wrongly is a usage error with its reason, and the wait does not start.
// contract: cli.process-wait.malformed-command-is-a-usage-error
func TestAProcessCommandWrittenWronglyIsAUsageError(t *testing.T) {
	cases := []struct {
		args []string
		want string
	}{
		{nil, "process requires an action"},
		{[]string{"stop", "12"}, "unknown command: process stop 12"},
		{[]string{"wait"}, "process wait requires a pid"},
		{[]string{"wait", "12", "13"}, "unexpected argument 13"},
		{[]string{"wait", "-1"}, "pid must be an integer from 1 to 2147483647"},
		{[]string{"wait", "+12"}, "pid must be an integer from 1 to 2147483647"},
		{[]string{"wait", "0"}, "pid must be an integer from 1 to 2147483647"},
		{[]string{"wait", "2147483648"}, "pid must be an integer from 1 to 2147483647"},
		{[]string{"wait", "--timeout", "5", "12"}, "unknown option --timeout"},
	}
	for _, c := range cases {
		var out bytes.Buffer
		err := runProcess(c.args, &out)
		var usageErr UsageError
		if !errors.As(err, &usageErr) || err.Error() != c.want {
			t.Errorf("runProcess(%q) = %v, want the usage error %q", c.args, err, c.want)
		}
		if out.Len() != 0 {
			t.Errorf("runProcess(%q) wrote %q", c.args, out.String())
		}
	}
}

// The help of process and of process wait is the usage text.
// contract: cli.process-wait.help-prints-the-usage
func TestTheHelpOfProcessIsTheUsageText(t *testing.T) {
	for _, args := range [][]string{{"--help"}, {"wait", "--help"}} {
		var out bytes.Buffer
		if err := runProcess(args, &out); err != nil {
			t.Fatalf("runProcess(%q) = %v", args, err)
		}
		if out.String() != Usage+"\n" {
			t.Fatalf("runProcess(%q) wrote %q", args, strings.SplitN(out.String(), "\n", 2)[0])
		}
	}
}
