//go:build windows

package windows

import (
	"archive/zip"
	"bufio"
	"bytes"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
)

// startedPipe is the variable that makes the test executable the started application: it writes what it received to the named
// pipe of the value and ends.
const startedPipe = "SOKSAK_TEST_STARTED_PIPE"

func TestMain(m *testing.M) {
	if pipe := os.Getenv(startedPipe); pipe != "" {
		os.Exit(reportStart(pipe))
	}
	os.Exit(m.Run())
}

// reportStart writes the arguments, whether the process has a console, the type of its standard input and output, and the show
// state of its startup information to the pipe, one line each.
func reportStart(pipe string) int {
	connection, err := DialPipe(pipe)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 2
	}
	defer connection.Close()
	var lines []string
	for _, argument := range os.Args[1:] {
		lines = append(lines, "argument "+argument)
	}
	window, _, _ := sys.NewLazySystemDLL("kernel32.dll").NewProc("GetConsoleWindow").Call()
	lines = append(lines, fmt.Sprintf("console %v", window != 0))
	for name, handle := range map[string]sys.Handle{"input": sys.Stdin, "output": sys.Stdout} {
		kind, _ := sys.GetFileType(handle)
		lines = append(lines, fmt.Sprintf("%s %d", name, kind))
	}
	var startup sys.StartupInfo
	sys.GetStartupInfo(&startup)
	lines = append(lines, fmt.Sprintf("show %v %d", startup.Flags&sys.STARTF_USESHOWWINDOW != 0, startup.ShowWindow))
	slices.Sort(lines[len(os.Args)-1:])
	_, err = io.WriteString(connection, strings.Join(lines, "\n")+"\n")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 2
	}
	return 0
}

// applicationFolder writes an application folder with the version file text and an executable, and returns the folder.
func applicationFolder(t *testing.T, text string) string {
	t.Helper()
	folder := filepath.Join(t.TempDir(), "soksak")
	if err := os.MkdirAll(filepath.Join(folder, "frontend"), 0o755); err != nil {
		t.Fatal(err)
	}
	for name, body := range map[string]string{"version": text, "sok-wailsv3.exe": "program", filepath.Join("frontend", "index.html"): "page"} {
		if err := os.WriteFile(filepath.Join(folder, name), []byte(body), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	return folder
}

// contract: sok.windows.application-folder-holds-the-version-file
func TestAWindowsApplicationIsAFolderWithTheVersionFile(t *testing.T) {
	folder := applicationFolder(t, "0.0.9\n")
	for path, want := range map[string]bool{folder: true, filepath.Dir(folder): false, filepath.Join(folder, "missing"): false,
		filepath.Join(folder, "version"): false} {
		got, err := windows{}.IsBundle(path)
		if err != nil || got != want {
			t.Fatalf("IsBundle(%s) = %v, %v, want %v", path, got, err, want)
		}
	}
	if running, err := (windows{}).ExecutableBundle(filepath.Join(folder, "sok-wailsv3.exe")); err != nil || running != folder {
		t.Fatalf("the running application is %q, %v, want %s", running, err, folder)
	}
	if running, err := (windows{}).ExecutableBundle(filepath.Join(folder, "frontend", "sok-wailsv3.exe")); err != nil || running != "" {
		t.Fatalf("an executable outside an application runs from %q, %v", running, err)
	}
	if version, err := (windows{}).BundleVersion(folder); err != nil || version != "0.0.9" {
		t.Fatalf("the version is %q, %v", version, err)
	}
	for _, text := range []string{"0.0.9", "0.0.9\n\n", "0.0.9\r\n", "\n"} {
		wrong := applicationFolder(t, text)
		_, err := windows{}.BundleVersion(wrong)
		if err == nil || !strings.Contains(err.Error(), "the version file must hold the version and one newline") {
			t.Fatalf("the version file %q gave %v", text, err)
		}
	}
}

// zipEntry is an entry of a test release.
type zipEntry struct {
	name, body string
	header     func(*zip.FileHeader)
}

// writeRelease writes a zip of the entries and returns its path.
func writeRelease(t *testing.T, entries ...zipEntry) string {
	t.Helper()
	var buffer bytes.Buffer
	writer := zip.NewWriter(&buffer)
	for _, entry := range entries {
		header := &zip.FileHeader{Name: entry.name, Method: zip.Deflate}
		if entry.header != nil {
			entry.header(header)
		}
		file, err := writer.CreateHeader(header)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := file.Write([]byte(entry.body)); err != nil {
			t.Fatal(err)
		}
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "release.zip")
	if err := os.WriteFile(path, buffer.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
	return path
}

// contract: sok.windows.release-extraction-accepts-only-files-and-folders
func TestTheWindowsReleaseExtractionAcceptsOnlyFilesAndFolders(t *testing.T) {
	release := writeRelease(t, zipEntry{name: "soksak/"}, zipEntry{name: "soksak/version", body: "0.0.9\n"},
		zipEntry{name: "soksak/frontend/index.html", body: "page"})
	folder := t.TempDir()
	if err := (windows{}).ExtractBundle(release, folder); err != nil {
		t.Fatal(err)
	}
	for name, want := range map[string]string{"version": "0.0.9\n", filepath.Join("frontend", "index.html"): "page"} {
		if body, err := os.ReadFile(filepath.Join(folder, "soksak", name)); err != nil || string(body) != want {
			t.Fatalf("%s holds %q, %v", name, body, err)
		}
	}
	link := func(header *zip.FileHeader) { header.SetMode(os.ModeSymlink | 0o777) }
	reparse := func(header *zip.FileHeader) { header.CreatorVersion = 0; header.ExternalAttrs = 0x400 }
	encrypted := func(header *zip.FileHeader) { header.Flags |= 0x1 }
	ansi := func(header *zip.FileHeader) { header.NonUTF8 = true }
	for _, entry := range []struct {
		entry zipEntry
		want  string
	}{
		{zipEntry{name: "/soksak/version"}, "release entry /soksak/version leaves the folder"},
		{zipEntry{name: "soksak/../version"}, "release entry soksak/../version leaves the folder"},
		{zipEntry{name: `soksak\version`}, `release entry soksak\version leaves the folder`},
		{zipEntry{name: "C:soksak/version"}, "release entry C:soksak/version leaves the folder"},
		{zipEntry{name: "soksak/version:stream"}, "release entry soksak/version:stream leaves the folder"},
		{zipEntry{name: "soksak/link", body: "version", header: link}, "release entry soksak/link is neither a regular file nor a folder"},
		{zipEntry{name: "soksak/point", header: reparse}, "release entry soksak/point is neither a regular file nor a folder"},
		{zipEntry{name: "soksak/secret", header: encrypted}, "release entry soksak/secret is encrypted"},
		{zipEntry{name: "soksak/é", header: ansi}, "release entry soksak/é is named outside ASCII without the UTF-8 flag"},
	} {
		release := writeRelease(t, entry.entry)
		err := windows{}.ExtractBundle(release, t.TempDir())
		if err == nil || err.Error() != entry.want {
			t.Fatalf("the entry %q gave %v, want %q", entry.entry.name, err, entry.want)
		}
	}
}

// contract: sok.windows.application-copy-copies-the-folder
func TestTheWindowsApplicationCopyCopiesTheFolder(t *testing.T) {
	source := applicationFolder(t, "0.0.9\n")
	destination := filepath.Join(t.TempDir(), "soksak.new")
	if err := (windows{}).CopyBundle(source, destination); err != nil {
		t.Fatal(err)
	}
	for name, want := range map[string]string{"version": "0.0.9\n", "sok-wailsv3.exe": "program", filepath.Join("frontend", "index.html"): "page"} {
		if body, err := os.ReadFile(filepath.Join(destination, name)); err != nil || string(body) != want {
			t.Fatalf("%s holds %q, %v", name, body, err)
		}
	}
	if err := (windows{}).CopyBundle(source, destination); err == nil || !os.IsExist(err) && !strings.Contains(err.Error(), "exists") {
		t.Fatalf("a copy to a destination that exists gave %v", err)
	}
}

// startedApplication writes an application folder whose executable is a copy of the test executable, which reports its start to a
// named pipe, and returns the folder and a function that reads the lines of the report. The read waits for the started executable
// to open the pipe, so the test waits for the start without a timer.
func startedApplication(t *testing.T) (string, func() []string) {
	t.Helper()
	folder := applicationFolder(t, "0.0.9\n")
	if err := os.Remove(filepath.Join(folder, "sok-wailsv3.exe")); err != nil {
		t.Fatal(err)
	}
	self, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	program, err := os.ReadFile(self)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "sok-fixture.exe"), program, 0o755); err != nil {
		t.Fatal(err)
	}
	pipe := fmt.Sprintf(`\\.\pipe\soksak-test-started-%d-%s`, os.Getpid(), filepath.Base(filepath.Dir(folder)))
	listener, err := ListenPipe(pipe)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	t.Setenv(startedPipe, pipe)
	read := func() []string {
		connection, err := listener.Accept()
		if err != nil {
			t.Fatal(err)
		}
		defer connection.Close()
		var lines []string
		scanner := bufio.NewScanner(connection)
		for scanner.Scan() {
			lines = append(lines, scanner.Text())
		}
		if err := scanner.Err(); err != nil {
			t.Fatal(err)
		}
		return lines
	}
	return folder, read
}

// A start gives the application the arguments in a new process group without a console and with the standard input and output on
// NUL, a character device; a start without activation asks the first show of the window not to activate it, and a start with
// activation gives no show state.
// contract: sok.windows.start-without-activation-shows-without-activating
func TestTheStartWithoutActivationShowsWithoutActivating(t *testing.T) {
	arguments := []string{"--config-dir", `C:\config with space`, `quote "inside"`}
	common := func(show string) []string {
		lines := []string{"console false", fmt.Sprintf("input %d", sys.FILE_TYPE_CHAR), fmt.Sprintf("output %d", sys.FILE_TYPE_CHAR), show}
		slices.Sort(lines)
		var want []string
		for _, argument := range arguments {
			want = append(want, "argument "+argument)
		}
		return append(want, lines...)
	}
	folder, read := startedApplication(t)
	if err := (windows{}).OpenApplication(folder, arguments, false); err != nil {
		t.Fatal(err)
	}
	if got, want := read(), common(fmt.Sprintf("show true %d", sys.SW_SHOWNOACTIVATE)); !slices.Equal(got, want) {
		t.Fatalf("the start without activation gave %q, want %q", got, want)
	}
	folder, read = startedApplication(t)
	if err := (windows{}).OpenApplication(folder, arguments, true); err != nil {
		t.Fatal(err)
	}
	if got, want := read(), common("show false 0"); !slices.Equal(got, want) {
		t.Fatalf("the start with activation gave %q, want %q", got, want)
	}
}
