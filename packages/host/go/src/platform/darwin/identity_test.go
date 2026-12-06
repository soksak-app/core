//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

// A directory is identified by the UUID of its volume and its inode: the identity has the form that ValidDirectoryIdentity
// accepts, two directories of one volume share the UUID and differ in the inode, and a path that does not exist is an error that
// names the path.
// contract: platform.darwin.directory-identity-is-the-volume-uuid-and-inode
func TestADirectoryIsIdentifiedByItsVolumeAndInode(t *testing.T) {
	system := implementation{}
	root := t.TempDir()
	second := filepath.Join(root, "second")
	if err := os.Mkdir(second, 0o700); err != nil {
		t.Fatal(err)
	}
	identities := map[string]string{}
	for _, path := range []string{root, second} {
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		identity, err := system.DirectoryIdentity(path, info)
		if err != nil || !system.ValidDirectoryIdentity(identity) {
			t.Fatalf("the identity of %s is %q and %v, want the form %s", path, identity, err, system.DirectoryIdentityForm())
		}
		if inode := fmt.Sprintf(":%d", info.Sys().(*syscall.Stat_t).Ino); !strings.HasSuffix(identity, inode) {
			t.Fatalf("the identity %q of %s does not end with the inode %s", identity, path, inode)
		}
		identities[path] = identity
	}
	volume := func(identity string) string { return identity[:strings.IndexByte(identity, ':')] }
	if volume(identities[root]) != volume(identities[second]) || identities[root] == identities[second] {
		t.Fatalf("the identities of two directories of one volume are %q and %q", identities[root], identities[second])
	}
	for _, identity := range []string{"", "0:1", "0123abcd-0000-0000-0000-000000000000:1", identities[root] + "x"} {
		if system.ValidDirectoryIdentity(identity) {
			t.Fatalf("the identity %q is accepted", identity)
		}
	}
	info, err := os.Stat(root)
	if err != nil {
		t.Fatal(err)
	}
	gone := filepath.Join(root, "gone")
	if _, err := system.DirectoryIdentity(gone, info); err == nil || !strings.Contains(err.Error(), gone) {
		t.Fatalf("the identity of a path that does not exist answered %v", err)
	}
}
