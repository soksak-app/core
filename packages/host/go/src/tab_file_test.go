package host

// The tab files of a view surface (docs/spec/native-surfaces.md#data-files, F2043).

import (
	"os"
	"path/filepath"
	"testing"
)

// contract: data-file.tab.names-a-file-of-the-surface
func TestATabFileIsAFileOfItsSurface(t *testing.T) {
	for _, surface := range []struct{ id, folder string }{
		{"tab-a1b2c3", "tab-a1b2c3"},
		{"spc-abcdef/left/notes.tree", "spc-abcdef%2Fleft%2Fnotes.tree"},
		{"overlay/tab-a1b2c3/guiprobe.gui", "overlay%2Ftab-a1b2c3%2Fguiprobe.gui"},
		{"dialog/main/notes/@modal-1", "dialog%2Fmain%2Fnotes%2F%40modal-1"},
	} {
		config := t.TempDir()
		text := "{\"text\":\"안녕\"}\n"
		appended, err := TabFileAppend(config, surface.id, "room.jsonl", text)
		if err != nil || appended != (DataFileAppendReply{Offset: 0, Size: int64(len(text))}) {
			t.Fatalf("%s: the append: %+v, %v", surface.id, appended, err)
		}
		folder := filepath.Join(config, "tab-files", surface.folder)
		for _, dir := range []string{filepath.Join(config, "tab-files"), folder} {
			if info, err := os.Stat(dir); err != nil || info.Mode().Perm() != 0o700 {
				t.Fatalf("%s: the folder %s is %v, %v", surface.id, dir, info, err)
			}
		}
		if info, err := os.Stat(filepath.Join(folder, "room.jsonl")); err != nil || info.Mode().Perm() != 0o600 {
			t.Fatalf("%s: the file is %v, %v", surface.id, info, err)
		}
		read, err := TabFileRead(config, surface.id, "room.jsonl", 0, int64(len(text)))
		if err != nil || read != (DataFileReadReply{Text: text, Size: int64(len(text))}) {
			t.Fatalf("%s: the read: %+v, %v", surface.id, read, err)
		}
		if _, err := os.Stat(filepath.Join(config, "plugin-data")); !os.IsNotExist(err) {
			t.Fatalf("%s: a tab file wrote the data folder of a plugin: %v", surface.id, err)
		}
		if err := TabFileRemove(config, surface.id, "room.jsonl"); err != nil {
			t.Fatalf("%s: the remove: %v", surface.id, err)
		}
		if _, err := os.Stat(filepath.Join(folder, "room.jsonl")); !os.IsNotExist(err) {
			t.Fatalf("%s: the removed file stays: %v", surface.id, err)
		}
		if err := TabFileRemove(config, surface.id, "room.jsonl"); err != nil {
			t.Fatalf("%s: the remove of a file that does not exist: %v", surface.id, err)
		}
	}
}

// contract: data-file.tab.refuses-a-surface-without-tab-state
func TestATabFileRefusesASurfaceWithoutTabState(t *testing.T) {
	config := t.TempDir()
	for _, surface := range []string{"service/main/notes", "dialog/main/notes/settings", "dialog/main/notes/@modal-0", "overlay/tab-a1b2c3", "spc-abcdef/left", "Tab-A", ""} {
		want := "data file room.jsonl: surface " + surface + " keeps no tab state"
		if _, err := TabFileAppend(config, surface, "room.jsonl", "x\n"); err == nil || err.Error() != want {
			t.Fatalf("the append of %q: %v, want %s", surface, err, want)
		}
		if _, err := TabFileRead(config, surface, "room.jsonl", 0, 0); err == nil || err.Error() != want {
			t.Fatalf("the read of %q: %v, want %s", surface, err, want)
		}
		if err := TabFileRemove(config, surface, "room.jsonl"); err == nil || err.Error() != want {
			t.Fatalf("the remove of %q: %v, want %s", surface, err, want)
		}
	}
	for _, name := range []string{"../x", "a/b", ""} {
		want := "data file " + name + " is not a file name"
		if _, err := TabFileAppend(config, "tab-a1b2c3", name, "x\n"); err == nil || err.Error() != want {
			t.Fatalf("the append of the name %q: %v, want %s", name, err, want)
		}
	}
	if _, err := os.Stat(filepath.Join(config, "tab-files")); !os.IsNotExist(err) {
		t.Fatalf("a refused call made tab-files: %v", err)
	}
}
