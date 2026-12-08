// Command fixture is the sidecar fixture program of the shared sidecar contract cases (README.md beside this file).
//
// A test builds this program, copies it under the executable name of a declared sidecar and writes a control file in the folder
// of the copy. The program reads the control file beside its program file, runs the startup operations in file order, then reads
// standard input line by line and applies the on-lines.
//
// Startup operations (before the first on-line; not allowed after it):
//
//	record-pid PATH          write the process id
//	append-pid PATH          append the process id
//	record-argv PATH         write each argument of the program on its own line, all at once
//	record-env NAME PATH     write the value of the environment variable NAME, no newline
//	touch PATH               create PATH when absent
//	append PATH TEXT         append TEXT and a newline to PATH
//	ignore-term              ignore the terminate signal
//	holder HOLD PIDPATH      start a process that copies HOLD to the standard output; write its process id
//	detached HOLD PIDPATH    start a process outside the process group that reads a line of HOLD; write its process id
//	wait PATH                read one line from PATH (a FIFO, a named pipe or a file)
//	stderr TEXT              write TEXT and a newline to standard error
//	stderr-raw TEXT          write TEXT without a newline to standard error
//	write TEXT               write TEXT and a newline to standard output
//	if-absent PATH LABEL     continue at "label LABEL" when PATH is absent
//	if-present PATH LABEL    continue at "label LABEL" when PATH exists
//	label NAME               target of if-absent and if-present
//	read-byte PATH           append one byte of standard input to PATH
//	keep-line PATH           append one line of standard input to PATH, with its line break
//	skip-line                read and discard one line of standard input
//	echo-line                read one line of standard input and write it to standard output
//	drain PATH               append the rest of standard input to PATH, then exit 0; the standard output stays open until then
//	sleep SECONDS            sleep, then exit 0 (never reads input)
//	exit CODE                exit with CODE, an exit code of the system: 0 to 255, on Windows 0 to 4294967295
//	signal NAME              end the program by the signal NAME (see below)
//	hold PATH                copy PATH to the standard output until its end, then exit 0 (never reads input)
//	endpoint SOCKET TOKEN    write the endpoint JSON of protocol 1 with the process id, SOCKET and TOKEN as JSON strings
//	hold-memory BYTES SECONDS  hold BYTES of memory and sleep SECONDS, then exit 0 (never reads input)
//
// A control file without an exit, sleep, hold, drain or on-line reads standard input until its end, and that reading blocks
// while the input stays open. A program that a test expects to end at once after its startup list ends with an exit operation.
//
// On-lines: "on SEL ACTION ARGS". SEL is N (the N-th input line, 1-based), "match GLOB" (the input line matches the shell
// pattern GLOB) or "any".
// ACTION: echo | tee PATH | keep PATH | keep-reply PATH TEXT | drop | reply TEXT | reply-body SURFACE | pad SURFACE BYTES
// | flood COUNT TEXT | exit CODE | signal NAME | wrap SURFACE KEY | reply-raw SURFACE | reply-fields TEXT | then OP (one
// operation of the startup list that does not read standard input: not record-argv, label, if-absent, if-present, read-byte,
// keep-line, skip-line, echo-line or drain).
// keep-reply appends the input line to PATH, then writes TEXT.
// wrap writes {"surface":"SURFACE","body":{"KEY":<the input line>}} and does not end the rule match: the next on-line that
// matches the same input line also applies. The other actions end the match, so one input line gets one terminal action and any
// wrap rules before it. SURFACE and KEY take no quote or backslash.
// reply-raw writes {"surface":"SURFACE","body":<the input line>}: the input line is the body as a JSON value.
// reply-fields writes TEXT with each {{NAME}} replaced by the value of the member NAME of the input line: the text of a string
// member without its quotes, or the digits of a number member; NAME takes letters, digits and _, and the last member of that
// name in the line is read. An input line without the member is an error. Like wrap, it does not end the rule match.
// pad writes {"surface":"SURFACE","body":"..."} whose body holds BYTES characters x.
// At-eof lines: "at-eof OP", OP is flood, write, append, exit, sleep, signal or wait. At-eof lines run in file order when
// standard input ends; the default is exit 0.
//
// Errors: a malformed or unknown line is reported on standard error as "fixture: <control path>:<line number>: <what it
// found>" and the program exits with status 2. An input line that no on-line matches is an error too. Text operands take the
// rest of the line verbatim.
//
// The signals: on macOS and Linux "signal NAME" sends the signal NAME (TERM, KILL, INT, HUP, ...) to the program, and
// ignore-term ignores SIGTERM. Windows has no signals: the terminate signal of a host is a console break event, which
// ignore-term ignores, and "signal NAME" ends the program with the exit code 1, the code with which a host force-kills a
// process there, except "signal TERM" while ignore-term holds.
//
// The paths: a PATH that names a FIFO opens as the system opens a FIFO, waiting for its other end. Windows has no FIFO in a
// folder, so a check names a named pipe (\\.\pipe\...) instead; an open of a pipe whose instance serves another client waits
// with WaitNamedPipe and opens it again. wait and the startup reads of standard input read one byte at a time, as a shell
// reads a pipe, so the bytes after their line stay for the next reader. On Windows a process cannot leave the job of its group,
// so detached fails there with status 2.
package main

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"

	"soksak.local/sidecar-fixture/platform"
	_ "soksak.local/sidecar-fixture/platform/unix"
	_ "soksak.local/sidecar-fixture/platform/windows"
)

// system is the behavior of the operating system that runs the program (platform/<os>/), registered when the program starts.
var system = platform.Current

// The variables that make a process of this program a helper process of holder or detached, and the operands of that helper.
const (
	roleVariable = "SOKSAK_SIDECAR_FIXTURE_ROLE"
	holdVariable = "SOKSAK_SIDECAR_FIXTURE_HOLD"
	pidVariable  = "SOKSAK_SIDECAR_FIXTURE_PID"
)

var (
	// control is the path of the control file, which the errors name.
	control string
	// lineno is the number of the control line that runs, which the errors name.
	lineno int
	// ignoringTerm is whether ignore-term ran.
	ignoringTerm bool
)

func main() {
	switch os.Getenv(roleVariable) {
	case "holder":
		os.Exit(runHolder(os.Getenv(holdVariable)))
	case "detached":
		os.Exit(runDetached(os.Getenv(holdVariable), os.Getenv(pidVariable)))
	}
	// The control file lies beside the program file, which the system names: a host may start the program under another first
	// argument, as a program run starts it under its declared name (docs/spec/native-surfaces.md#program-runs).
	program, err := os.Executable()
	if err != nil {
		fmt.Fprintf(os.Stderr, "fixture: the program file: %v\n", err)
		os.Exit(2)
	}
	control = filepath.Join(filepath.Dir(program), "control")
	run()
}

// fail reports what the control line holds and exits with status 2.
func fail(what string) {
	fmt.Fprintf(os.Stderr, "fixture: %s:%d: %s\n", control, lineno, what)
	os.Exit(2)
}

// operands are the words of a control line after its operation word.
type operands struct {
	op   string
	rest string
	w    string
}

// newOperands splits line into its operation word and the rest after one space.
func newOperands(line string) *operands {
	// silent: a line without a space is its operation word alone, and the rest is read below from the line itself.
	op, _, _ := strings.Cut(line, " ")
	rest := strings.TrimPrefix(strings.TrimPrefix(line, op), " ")
	return &operands{op: op, rest: rest}
}

// take moves the first word of rest into w; rest keeps the text after that word.
func (o *operands) take() string {
	w, after, found := strings.Cut(o.rest, " ")
	o.w = w
	if found {
		o.rest = after
	} else {
		o.rest = ""
	}
	return w
}

func (o *operands) need(what string) string {
	if o.take() == "" {
		fail(o.op + " needs a " + what)
	}
	return o.w
}

func (o *operands) needNumber(what string) int {
	w := o.need(what)
	if strings.Trim(w, "0123456789") != "" {
		fail(o.op + " needs a whole number for " + what + ": " + w)
	}
	n, err := strconv.Atoi(w)
	if err != nil {
		fail(o.op + " needs a whole number for " + what + ": " + w)
	}
	return n
}

func (o *operands) needSurface() string {
	w := o.need("surface")
	if strings.ContainsAny(w, `"\`) {
		fail(o.op + " needs a surface name without quotes or backslashes: " + w)
	}
	return w
}

func (o *operands) end() {
	if o.rest != "" {
		fail(o.op + " has extra text: " + o.rest)
	}
}

// writeOut writes text to the standard output at once.
func writeOut(text string) {
	writeStream(os.Stdout, text)
}

// writeStream writes text to the standard stream stream. A stream that the host closed ends the program with the status 1, as
// the broken pipe ends the write of a shell.
func writeStream(stream *os.File, text string) {
	if _, err := stream.WriteString(text); err != nil {
		os.Exit(1)
	}
}

// writeFile writes text to path, or appends it.
func writeFile(path, text string, appendTo bool) error {
	flags := os.O_WRONLY | os.O_CREATE | os.O_TRUNC
	if appendTo {
		flags = os.O_WRONLY | os.O_CREATE | os.O_APPEND
	}
	file, err := system.OpenPath(path, flags)
	if err != nil {
		return err
	}
	_, err = file.WriteString(text)
	return errors.Join(err, file.Close())
}

// readLine reads one line of standard input without its line break; a line that the end of the input cut is no line.
func readLine() (string, bool) {
	var line []byte
	for {
		b, ok := readByte()
		if !ok {
			return "", false
		}
		if b == '\n' {
			return string(line), true
		}
		line = append(line, b)
	}
}

// readByte reads one byte of standard input. The startup operations read standard input one byte at a time, as a shell reads a
// pipe, so they take no byte after the ones that they use and the writer of the input stays where they left it.
func readByte() (byte, bool) {
	var b [1]byte
	for {
		n, err := os.Stdin.Read(b[:])
		if n == 1 {
			return b[0], true
		}
		if err != nil {
			return 0, false
		}
	}
}

// jsonString writes text as a JSON string literal: backslash, quote and the control characters are escaped.
func jsonString(text string) string {
	var out strings.Builder
	out.WriteByte('"')
	for i := 0; i < len(text); i++ {
		c := text[i]
		switch {
		case c == '\\':
			out.WriteString(`\\`)
		case c == '"':
			out.WriteString(`\"`)
		case c >= 0x01 && c <= 0x1f:
			fmt.Fprintf(&out, `\u%04x`, c)
		default:
			out.WriteByte(c)
		}
	}
	out.WriteByte('"')
	return out.String()
}

// runOp runs one operation shared by the startup list, then-lines and at-eof lines; line is one control line without its
// line number.
func runOp(line string) {
	o := newOperands(line)
	switch o.op {
	case "record-pid", "append-pid":
		path := o.need("path")
		o.end()
		if err := writeFile(path, strconv.Itoa(os.Getpid())+"\n", o.op == "append-pid"); err != nil {
			if o.op == "append-pid" {
				fail("cannot append to " + path)
			}
			fail("cannot write " + path)
		}
	case "record-env":
		name := o.need("name")
		path := o.need("path")
		o.end()
		if strings.Trim(name, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_") != "" {
			fail("not an environment variable name: " + name)
		}
		// The value as a command substitution gives it: without its trailing newlines.
		value := strings.TrimRight(os.Getenv(name), "\n")
		if err := writeFile(path, value, false); err != nil {
			fail("cannot write " + path)
		}
	case "touch":
		path := o.need("path")
		o.end()
		if err := writeFile(path, "", true); err != nil {
			fail("cannot create " + path)
		}
	case "append":
		path := o.need("path")
		if err := writeFile(path, o.rest+"\n", true); err != nil {
			fail("cannot append to " + path)
		}
	case "ignore-term":
		o.end()
		system.IgnoreTerm()
		ignoringTerm = true
	case "holder":
		hold := o.need("hold")
		pidPath := o.need("path")
		o.end()
		pid, err := startHolder(hold)
		if err != nil {
			fail("holder could not start: " + err.Error())
		}
		if err := writeFile(pidPath, strconv.Itoa(pid)+"\n", false); err != nil {
			fail("cannot write " + pidPath)
		}
	case "detached":
		hold := o.need("hold")
		pidPath := o.need("path")
		o.end()
		if err := startDetached(hold, pidPath); err != nil {
			fail("detached could not start the session leader")
		}
	case "wait":
		path := o.need("path")
		o.end()
		if !readLineOf(path) {
			fail("cannot read a line from " + path)
		}
	case "stderr":
		writeStream(os.Stderr, o.rest+"\n")
	case "stderr-raw":
		writeStream(os.Stderr, o.rest)
	case "write", "reply":
		writeOut(o.rest + "\n")
	case "hold":
		path := o.need("path")
		o.end()
		os.Exit(copyToOutput(path))
	case "endpoint":
		socket := o.need("socket")
		token := o.need("token")
		o.end()
		endpoint := fmt.Sprintf(`{"protocol":1,"pid":%d,"socket":%s,"token":%s}`, os.Getpid(), jsonString(socket), jsonString(token))
		writeOut(endpoint + "\n")
	case "hold-memory":
		bytes := o.needNumber("bytes")
		seconds := o.needNumber("seconds")
		o.end()
		held := make([]byte, bytes)
		for i := range held {
			held[i] = 'a'
		}
		// timer clock hold-memory end: the command holds the memory for the seconds that its control line names, so elapsed time is
		// its input, and the end of the hold ends the process.
		time.Sleep(time.Duration(seconds) * time.Second)
		if len(held) != bytes {
			os.Exit(1)
		}
		os.Exit(0)
	case "sleep":
		seconds := o.needNumber("seconds")
		o.end()
		// timer clock sleep end: the command runs for the seconds that its control line names, so elapsed time is its input, and the
		// end of the sleep ends the process.
		time.Sleep(time.Duration(seconds) * time.Second)
		os.Exit(0)
	case "exit":
		code := o.needNumber("code")
		o.end()
		if code > system.MaxExitCode() {
			fail(fmt.Sprintf("exit code above %d: %s", system.MaxExitCode(), o.w))
		}
		os.Exit(code)
	case "signal":
		name := o.need("name")
		o.end()
		if err := system.SignalSelf(name, ignoringTerm); err != nil {
			fail("cannot send signal " + name)
		}
	case "flood":
		count := o.needNumber("count")
		for range count {
			writeOut(o.rest + "\n")
		}
	case "pad":
		surface := o.needSurface()
		count := o.needNumber("bytes")
		o.end()
		writeOut(`{"surface":"` + surface + `","body":"` + strings.Repeat("x", count) + "\"}\n")
	default:
		fail("unknown operation: " + o.op)
	}
}

// readLineOf reads one line from the file at path.
func readLineOf(path string) bool {
	file, err := system.OpenPath(path, os.O_RDONLY)
	if err != nil {
		return false
	}
	defer file.Close()
	// The line is read one byte at a time, as a shell reads a FIFO, so the lines after it stay for the next reader.
	var b [1]byte
	for {
		n, err := file.Read(b[:])
		if n == 1 && b[0] == '\n' {
			return true
		}
		if n == 0 && err != nil {
			return false
		}
	}
}

// copyToOutput copies the file at path to the standard output until its end and answers the exit code of a cat.
func copyToOutput(path string) int {
	file, err := system.OpenPath(path, os.O_RDONLY)
	if err != nil {
		fmt.Fprintf(os.Stderr, "fixture: %s: %v\n", path, err)
		return 1
	}
	defer file.Close()
	if _, err := io.Copy(os.Stdout, file); err != nil {
		return 1
	}
	return 0
}

// helper is a command of this program in a helper role.
func helper(role, hold, pidPath string) (*exec.Cmd, error) {
	program, err := os.Executable()
	if err != nil {
		return nil, err
	}
	command := exec.Command(program)
	command.Env = append(os.Environ(), roleVariable+"="+role, holdVariable+"="+hold, pidVariable+"="+pidPath)
	return command, nil
}

// startHolder starts the process of holder in the process group of the program: it copies hold to the standard output of the
// program, which it keeps open until it ends.
func startHolder(hold string) (int, error) {
	command, err := helper("holder", hold, "")
	if err != nil {
		return 0, err
	}
	command.Stdout = os.Stdout
	command.Stderr = os.Stderr
	if err := command.Start(); err != nil {
		return 0, err
	}
	return command.Process.Pid, nil
}

// runHolder is the process of holder.
func runHolder(hold string) int {
	return copyToOutput(hold)
}

// startDetached starts the process of detached outside the process group of the program (detachedAttributes), with the
// standard streams of the program, and returns once the process has left the group.
func startDetached(hold, pidPath string) error {
	command, err := helper("detached", hold, pidPath)
	if err != nil {
		return err
	}
	command.Stdin, command.Stdout, command.Stderr = os.Stdin, os.Stdout, os.Stderr
	command.SysProcAttr = system.DetachedAttributes()
	return command.Start()
}

// runDetached is the process of detached: it writes its process id and reads one line of hold.
func runDetached(hold, pidPath string) int {
	if err := writeFile(pidPath, strconv.Itoa(os.Getpid()), false); err != nil {
		return 1
	}
	if !readLineOf(hold) {
		return 1
	}
	return 0
}

// checkOn checks the selector and the action word of the on-line line.
func checkOn(line string) {
	o := &operands{op: "on", rest: strings.TrimPrefix(line, "on ")}
	switch w := o.take(); {
	case w == "any":
	case w == "match":
		o.take()
	case w == "" || strings.Trim(w, "0123456789") != "":
		fail("unknown selector: " + w)
	}
	switch w := o.take(); w {
	case "echo", "tee", "keep", "keep-reply", "drop", "reply", "reply-body", "reply-raw", "reply-fields", "pad", "flood", "exit",
		"signal", "wrap", "then":
	default:
		fail("unknown action: " + w)
	}
}

// rule is one control line of the rules or of the at-eof list, with its line number.
type rule struct {
	lineno int
	text   string
}

// memberName is the form of a member name of reply-fields.
var memberName = regexp.MustCompile(`^[A-Za-z0-9_]+$`)

// applyRules applies the on-lines that match the input line line, which is input line n.
func applyRules(rules []rule, n int, line string) {
	matched := false
	for _, r := range rules {
		lineno = r.lineno
		o := &operands{op: "on", rest: strings.TrimPrefix(r.text, "on ")}
		hit := false
		switch w := o.take(); w {
		case "any":
			hit = true
		case "match":
			hit = globMatch(o.take(), line)
		default:
			number, err := strconv.Atoi(w)
			hit = err == nil && number == n
		}
		if !hit {
			continue
		}
		o.op = o.take()
		switch o.op {
		case "echo":
			o.end()
			writeOut(line + "\n")
		case "drop":
			o.end()
		case "tee":
			path := o.need("path")
			writeOut(line + "\n")
			if err := writeFile(path, line+"\n", true); err != nil {
				fail("cannot append to " + path)
			}
		case "keep":
			path := o.need("path")
			o.end()
			if err := writeFile(path, line+"\n", true); err != nil {
				fail("cannot append to " + path)
			}
		case "keep-reply":
			path := o.need("path")
			if o.rest == "" {
				fail("keep-reply needs a reply text")
			}
			if err := writeFile(path, line+"\n", true); err != nil {
				fail("cannot append to " + path)
			}
			writeOut(o.rest + "\n")
		case "reply-body":
			surface := o.needSurface()
			o.end()
			writeOut(`{"surface":"` + surface + `","body":` + jsonString(line) + "}\n")
		case "reply-raw":
			surface := o.needSurface()
			o.end()
			writeOut(`{"surface":"` + surface + `","body":` + line + "}\n")
		case "wrap":
			surface := o.needSurface()
			key := o.need("key")
			o.end()
			if strings.ContainsAny(key, `"\`) {
				fail("wrap needs a key without quotes or backslashes: " + key)
			}
			writeOut(`{"surface":"` + surface + `","body":{"` + key + `":` + line + "}}\n")
			matched = true
			continue
		case "reply-fields":
			if o.rest == "" {
				fail("reply-fields needs a reply text")
			}
			writeOut(replyFields(o.rest, n, line) + "\n")
			matched = true
			continue
		case "then":
			runOp(o.rest)
			return
		default:
			runOp(o.op + " " + o.rest)
			return
		}
		return
	}
	if !matched {
		fmt.Fprintf(os.Stderr, "fixture: %s: input line %d matches no on-line\n", control, n)
		os.Exit(2)
	}
}

// replyFields replaces each {{NAME}} of text with the value of the last member NAME of the input line line.
func replyFields(text string, n int, line string) string {
	out := text
	for {
		open := strings.Index(out, "{{")
		if open < 0 || !strings.Contains(out[open:], "}}") {
			return out
		}
		key := out[open+2:]
		key = key[:strings.Index(key, "}}")]
		if !memberName.MatchString(key) {
			fail("reply-fields takes member names of letters, digits and _: " + key)
		}
		value := ""
		if found := regexp.MustCompile(`.*"` + key + `":"([^"]*)".*`).FindStringSubmatch(line); found != nil {
			value = found[1]
		}
		if value == "" {
			if found := regexp.MustCompile(`.*"` + key + `":([0-9]+).*`).FindStringSubmatch(line); found != nil {
				value = found[1]
			}
		}
		if value == "" {
			fail(fmt.Sprintf("input line %d has no member %s", n, key))
		}
		placeholder := "{{" + key + "}}"
		at := strings.Index(out, placeholder)
		out = out[:at] + value + out[at+len(placeholder):]
	}
}

// globMatch reports whether text matches the shell pattern pattern: * any text, ? one character, [...] one character of the
// set or, with a leading !, outside it; a backslash takes the next character as it is.
func globMatch(pattern, text string) bool {
	p, t := []rune(pattern), []rune(text)
	var match func(i, j int) bool
	match = func(i, j int) bool {
		for i < len(p) {
			switch p[i] {
			case '*':
				for k := j; k <= len(t); k++ {
					if match(i+1, k) {
						return true
					}
				}
				return false
			case '?':
				if j >= len(t) {
					return false
				}
				i, j = i+1, j+1
			case '[':
				end := i + 1
				if end < len(p) && p[end] == '!' {
					end++
				}
				if end < len(p) && p[end] == ']' {
					end++
				}
				for end < len(p) && p[end] != ']' {
					end++
				}
				if end >= len(p) {
					// An unclosed bracket is a character of the text.
					if j >= len(t) || t[j] != '[' {
						return false
					}
					i, j = i+1, j+1
					continue
				}
				if j >= len(t) || !inSet(p[i+1:end], t[j]) {
					return false
				}
				i, j = end+1, j+1
			case '\\':
				if i+1 < len(p) {
					i++
				}
				fallthrough
			default:
				if j >= len(t) || t[j] != p[i] {
					return false
				}
				i, j = i+1, j+1
			}
		}
		return j == len(t)
	}
	return match(0, 0)
}

// inSet reports whether c is in the bracket set set, the text between [ and ].
func inSet(set []rune, c rune) bool {
	negate := len(set) > 0 && set[0] == '!'
	if negate {
		set = set[1:]
	}
	in := false
	for i := 0; i < len(set); i++ {
		if i+2 < len(set) && set[i+1] == '-' {
			if set[i] <= c && c <= set[i+2] {
				in = true
			}
			i += 2
			continue
		}
		if set[i] == c {
			in = true
		}
	}
	return in != negate
}

// run reads the control file and runs it.
func run() {
	data, err := os.ReadFile(control)
	if err != nil {
		fmt.Fprintf(os.Stderr, "fixture: %s: control file cannot be read\n", control)
		os.Exit(2)
	}
	text := string(data)
	lines := strings.Split(text, "\n")
	// A last line without a line break is a line; the empty text after the last line break is none.
	if strings.HasSuffix(text, "\n") || text == "" {
		lines = lines[:len(lines)-1]
	}
	startup := true
	var rules, eofOps []rule
	for index := 0; index < len(lines); index++ {
		line := lines[index]
		lineno = index + 1
		o := newOperands(line)
		switch o.op {
		case "on":
			checkOn(line)
			startup = false
			rules = append(rules, rule{lineno, line})
			continue
		case "at-eof":
			// silent: an operation without a space is its first word alone; only that word is judged here.
			switch first, _, _ := strings.Cut(o.rest, " "); first {
			case "flood", "write", "append", "exit", "sleep", "signal", "wait":
			default:
				fail("not an at-eof operation: " + first)
			}
			eofOps = append(eofOps, rule{lineno, o.rest})
			continue
		}
		if !startup {
			fail("startup operation after the first on-line")
		}
		switch o.op {
		case "record-argv":
			path := o.need("path")
			o.end()
			var argv strings.Builder
			for _, argument := range os.Args[1:] {
				argv.WriteString(argument + "\n")
			}
			// The arguments go to a part file that replaces PATH at once, so a reader sees all of them or none.
			if writeFile(path+".part", argv.String(), false) != nil || os.Rename(path+".part", path) != nil {
				fail("cannot write " + path)
			}
		case "label":
			o.need("name")
			o.end()
		case "if-absent", "if-present":
			path := o.need("path")
			label := o.need("label")
			o.end()
			_, statErr := os.Stat(path)
			present := statErr == nil
			if present == (o.op == "if-present") {
				index = labelIndex(lines, label, index)
			}
		case "read-byte":
			path := o.need("path")
			o.end()
			if b, ok := readByte(); ok {
				if err := writeFile(path, string([]byte{b}), true); err != nil {
					fail("cannot append to " + path)
				}
			} else if err := writeFile(path, "", true); err != nil {
				fail("cannot append to " + path)
			}
		case "keep-line":
			path := o.need("path")
			o.end()
			line, ok := readLine()
			if !ok {
				fail("standard input ends before a line")
			}
			if err := writeFile(path, line+"\n", true); err != nil {
				fail("cannot append to " + path)
			}
		case "echo-line":
			o.end()
			line, ok := readLine()
			if !ok {
				fail("standard input ends before a line")
			}
			writeOut(line + "\n")
		case "skip-line":
			o.end()
			if _, ok := readLine(); !ok {
				fail("standard input ends before a line")
			}
		case "drain":
			path := o.need("path")
			o.end()
			file, err := system.OpenPath(path, os.O_WRONLY|os.O_CREATE|os.O_APPEND)
			if err != nil {
				fail("cannot append to " + path)
			}
			_, copyErr := io.Copy(file, os.Stdin)
			if errors.Join(copyErr, file.Close()) != nil {
				os.Exit(1)
			}
			os.Exit(0)
		default:
			runOp(line)
		}
	}
	// The rules read standard input through a buffer: no operation reads it after them.
	input := bufio.NewReader(os.Stdin)
	n := 0
	for {
		line, err := input.ReadString('\n')
		if line == "" && err != nil {
			break
		}
		n++
		applyRules(rules, n, strings.TrimSuffix(line, "\n"))
		if err != nil {
			break
		}
	}
	for _, op := range eofOps {
		lineno = op.lineno
		runOp(op.text)
	}
	os.Exit(0)
}

// labelIndex is the index of the line "label name" of the startup section, from which the reading continues; a label that the
// startup section does not hold fails at the line at.
func labelIndex(lines []string, name string, at int) int {
	for index, line := range lines {
		if line == "label "+name {
			return index
		}
		if line == "on" || strings.HasPrefix(line, "on ") || line == "at-eof" || strings.HasPrefix(line, "at-eof ") {
			break
		}
	}
	lineno = at + 1
	fail("label " + name + " is not in the startup section")
	return at
}
