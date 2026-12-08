package host

// The data files of a plugin (docs/spec/native-surfaces.md#data-files, F2043).

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"testing"
)

// contract: data-file.append.answers-the-offset-and-the-size, data-file.read.answers-the-range
func TestDataFileAppendsAndReadsARange(t *testing.T) {
	config := t.TempDir()
	read, err := DataFileRead(config, "plugin-x", "room.jsonl", 0, 0)
	if err != nil || read != (DataFileReadReply{Text: "", Size: 0}) {
		t.Fatalf("a file that does not exist: %+v, %v", read, err)
	}
	first := "{\"text\":\"안녕\"}\n"
	appended, err := DataFileAppend(config, "plugin-x", "room.jsonl", first)
	if err != nil || appended != (DataFileAppendReply{Offset: 0, Size: int64(len(first))}) {
		t.Fatalf("the first append: %+v, %v", appended, err)
	}
	second := "{\"text\":\"two\"}\n"
	appended, err = DataFileAppend(config, "plugin-x", "room.jsonl", second)
	size := int64(len(first) + len(second))
	if err != nil || appended != (DataFileAppendReply{Offset: int64(len(first)), Size: size}) {
		t.Fatalf("the second append: %+v, %v", appended, err)
	}
	empty, err := DataFileAppend(config, "plugin-x", "room.jsonl", "")
	if err != nil || empty != (DataFileAppendReply{Offset: size, Size: size}) {
		t.Fatalf("an empty append: %+v, %v", empty, err)
	}
	folder := filepath.Join(config, "plugin-data", "plugin-x", "files")
	if info, err := os.Stat(folder); err != nil || info.Mode().Perm() != 0o700 {
		t.Fatalf("the folder is %v, %v", info, err)
	}
	if info, err := os.Stat(filepath.Join(folder, "room.jsonl")); err != nil || info.Mode().Perm() != 0o600 {
		t.Fatalf("the file is %v, %v", info, err)
	}
	read, err = DataFileRead(config, "plugin-x", "room.jsonl", int64(len(first)), size)
	if err != nil || read != (DataFileReadReply{Text: second, Size: size}) {
		t.Fatalf("the range of the second line: %+v, %v", read, err)
	}
	read, err = DataFileRead(config, "plugin-x", "room.jsonl", 0, size)
	if err != nil || read.Text != first+second {
		t.Fatalf("the whole file: %+v, %v", read, err)
	}
}

// contract: data-file.append.one-after-the-other
func TestDataFileAppendsOneAfterTheOther(t *testing.T) {
	config := t.TempDir()
	const count = 32
	replies := make([]DataFileAppendReply, count)
	texts := make([]string, count)
	var wait sync.WaitGroup
	for index := 0; index < count; index++ {
		texts[index] = fmt.Sprintf("%02d:%s\n", index, strings.Repeat("x", 4096))
		wait.Add(1)
		go func(index int) {
			defer wait.Done()
			reply, err := DataFileAppend(config, "plugin-x", "room.jsonl", texts[index])
			if err != nil {
				t.Errorf("append %d: %v", index, err)
			}
			replies[index] = reply
		}(index)
	}
	wait.Wait()
	order := make([]int, count)
	for index := range order {
		order[index] = index
	}
	sort.Slice(order, func(a, b int) bool { return replies[order[a]].Offset < replies[order[b]].Offset })
	var at int64
	for _, index := range order {
		reply := replies[index]
		if reply.Offset != at || reply.Size != at+int64(len(texts[index])) {
			t.Fatalf("append %d answered %+v at %d", index, reply, at)
		}
		read, err := DataFileRead(config, "plugin-x", "room.jsonl", reply.Offset, reply.Size)
		if err != nil || read.Text != texts[index] {
			t.Fatalf("the bytes of append %d: %v", index, err)
		}
		at = reply.Size
	}
}

// contract: data-file.read.refuses-a-range
func TestDataFileReadRefusesARange(t *testing.T) {
	config := t.TempDir()
	text := "a안b\n"
	if _, err := DataFileAppend(config, "plugin-x", "room.jsonl", text); err != nil {
		t.Fatal(err)
	}
	size := len(text)
	for _, refused := range []struct {
		from, to int64
		message  string
	}{
		{0, int64(size + 1), fmt.Sprintf("data file room.jsonl: range 0 to %d is outside 0 to %d", size+1, size)},
		{3, 2, fmt.Sprintf("data file room.jsonl: range 3 to 2 is outside 0 to %d", size)},
		{0, 2, "data file room.jsonl: bytes 0 to 2 are not UTF-8"},
	} {
		if _, err := DataFileRead(config, "plugin-x", "room.jsonl", refused.from, refused.to); err == nil || err.Error() != refused.message {
			t.Fatalf("range %d to %d: %v, want %s", refused.from, refused.to, err, refused.message)
		}
	}
	long := strings.Repeat("y", 1048577)
	if _, err := DataFileAppend(config, "plugin-x", "long.txt", long); err != nil {
		t.Fatal(err)
	}
	if _, err := DataFileRead(config, "plugin-x", "long.txt", 0, 1048577); err == nil || err.Error() != "data file long.txt: range 0 to 1048577 is longer than 1048576 bytes" {
		t.Fatalf("a long range: %v", err)
	}
	if read, err := DataFileRead(config, "plugin-x", "long.txt", 1, 1048577); err != nil || len(read.Text) != 1048576 {
		t.Fatalf("a range of 1048576 bytes: %v", err)
	}
}

// contract: data-file.remove.removes-the-file
func TestDataFileRemoveRemovesTheFile(t *testing.T) {
	config := t.TempDir()
	if err := DataFileRemove(config, "plugin-x", "room.jsonl"); err != nil {
		t.Fatalf("a remove of a file that does not exist: %v", err)
	}
	if _, err := DataFileAppend(config, "plugin-x", "room.jsonl", "line\n"); err != nil {
		t.Fatal(err)
	}
	if err := DataFileRemove(config, "plugin-x", "room.jsonl"); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(config, "plugin-data", "plugin-x", "files", "room.jsonl")); !os.IsNotExist(err) {
		t.Fatalf("the file stays: %v", err)
	}
	if read, err := DataFileRead(config, "plugin-x", "room.jsonl", 0, 0); err != nil || read.Size != 0 {
		t.Fatalf("a read after the remove: %+v, %v", read, err)
	}
	if appended, err := DataFileAppend(config, "plugin-x", "room.jsonl", "again\n"); err != nil || appended.Offset != 0 {
		t.Fatalf("an append after the remove: %+v, %v", appended, err)
	}
}

// contract: data-file.name.refuses-a-path
func TestDataFileRefusesANameAndAPlugin(t *testing.T) {
	config := t.TempDir()
	for _, name := range []string{"../x", "a/b", "", ".hidden", "A.txt", strings.Repeat("a", 129)} {
		if _, err := DataFileAppend(config, "plugin-x", name, "x"); err == nil || err.Error() != fmt.Sprintf("data file %s is not a file name", name) {
			t.Fatalf("append to %q: %v", name, err)
		}
		if _, err := DataFileRead(config, "plugin-x", name, 0, 0); err == nil || err.Error() != fmt.Sprintf("data file %s is not a file name", name) {
			t.Fatalf("read of %q: %v", name, err)
		}
		if err := DataFileRemove(config, "plugin-x", name); err == nil || err.Error() != fmt.Sprintf("data file %s is not a file name", name) {
			t.Fatalf("remove of %q: %v", name, err)
		}
	}
	if _, err := DataFileAppend(config, "../x", "room.jsonl", "x"); err == nil || err.Error() != "data file: plugin ../x is not a plugin identifier" {
		t.Fatalf("a plugin that is not an identifier: %v", err)
	}
	if _, err := os.Stat(filepath.Join(config, "plugin-data")); !os.IsNotExist(err) {
		t.Fatalf("a refusal made a folder: %v", err)
	}
	if _, err := DataFileAppend(config, "plugin-x", strings.Repeat("a", 128), "x"); err != nil {
		t.Fatalf("a name of 128 characters: %v", err)
	}
}
