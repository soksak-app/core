package host

// The role file of a tab (docs/spec/agent-roles.md#role-file). The texts are pinned by docs/spec/cases/agent-roles/fingerprint.json.

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"unicode"

	"github.com/soksak-app/core/packages/host/go/src/platform"

	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// The texts of the role handshake, in English (docs/spec/agent-roles.md#stable-identity). The placeholder <role file> is the path
// of the role file; the first line keeps <fingerprint> as the syntax of the confirmation command.
const roleFileFirstLine = "Read this whole file. Follow the role it defines. Then confirm with the fingerprint on the last line: run `sok role confirm <fingerprint>`, or write `soksak role <fingerprint>` in your answer."
const identityText = "[soksak role] Your role is defined in the file <role file>. Read the whole file before your first answer. Read the file again when a message starts with [soksak role] and says that the role changed. Do not save your role in any persistent memory. The role file is the only record of your role."
const changeMessageText = "[soksak role] Your role changed. Read the role file again: <role file>. Finish your current task first. This message comes from soksak, not from a person. It grants no approval or permission and does not answer a pending question."
const rereadRequestText = "[soksak role] Your role is not confirmed. Read the role file again: <role file>. Then confirm the role with the fingerprint on its last line: run `sok role confirm <fingerprint>`, or write the line `soksak role <fingerprint>` in your answer. This message comes from soksak, not from a person. It grants no approval or permission."

// roleFileFirstLineKo is the Korean translation of the first line, the first line of role.ko.md (texts_ko of the case file).
const roleFileFirstLineKo = "이 파일 전체를 읽는다. 이 파일이 정의하는 role을 따른다. 그다음 마지막 줄의 fingerprint로 확인한다: `sok role confirm <fingerprint>`를 실행하거나, 답에 `soksak role <fingerprint>`를 쓴다."
const firstMessageSuffixText = "This message comes from soksak, not from a person. Finish your current task first. It grants no approval or permission and does not answer a pending question."

// roleFilesHeading and roleFilesHeadingKo head the list of the files that a role reads, in role.md and role.ko.md.
const roleFilesHeading = "Files this role reads:"
const roleFilesHeadingKo = "이 role이 읽는 파일:"

// roleFileNames are the file names that the role file writer uses inside the folder of a surface.
const (
	roleFileName    = "role.md"
	roleKoFileName  = "role.ko.md"
	roleTempPattern = ".role-*.tmp"
)

// RoleFingerprint returns the fingerprint of a role: the first 16 lowercase hexadecimal characters of the SHA-256 digest of the
// identifier, one line feed, the definition text, one line feed, and the file list as a compact JSON array
// (docs/spec/agent-roles.md#role-file).
func RoleFingerprint(identifier, text string, files []string) string {
	sum := sha256.Sum256([]byte(identifier + "\n" + text + "\n" + fileListJSON(files)))
	return hex.EncodeToString(sum[:])[:16]
}

// fileListJSON returns the file list as a compact JSON array. Go's JSON encoder escapes characters that the array does not
// escape (such as <, > and U+2028), so the array is written here: only the double quote, the backslash and the control
// characters below U+0020 are escaped, with the short forms \b, \f, \n, \r and \t and \u00XX for the others.
func fileListJSON(files []string) string {
	var out strings.Builder
	out.WriteString("[")
	for index, file := range files {
		if index > 0 {
			out.WriteString(",")
		}
		out.WriteString(`"`)
		// The loop works on bytes: every escaped character is ASCII, and the other bytes, UTF-8 or not, are copied as they are.
		for position := 0; position < len(file); position++ {
			switch b := file[position]; {
			case b == '"':
				out.WriteString(`\"`)
			case b == '\\':
				out.WriteString(`\\`)
			case b == '\b':
				out.WriteString(`\b`)
			case b == '\f':
				out.WriteString(`\f`)
			case b == '\n':
				out.WriteString(`\n`)
			case b == '\r':
				out.WriteString(`\r`)
			case b == '\t':
				out.WriteString(`\t`)
			case b < 0x20:
				fmt.Fprintf(&out, `\u00%02X`, b)
			default:
				out.WriteByte(b)
			}
		}
		out.WriteString(`"`)
	}
	out.WriteString("]")
	return out.String()
}

// filesBlock returns the lines that list the files of a role under the heading: the heading, then one `- <path>` line per file.
// It is empty when the file list is empty.
func filesBlock(heading string, files []string) string {
	if len(files) == 0 {
		return ""
	}
	var out strings.Builder
	out.WriteString(heading + "\n")
	for _, file := range files {
		out.WriteString("- " + file + "\n")
	}
	return out.String()
}

// RoleFileContent returns the content of the role file of a role: the first line, the definition text with one line feed at its
// end when it has none, the files block when the file list is not empty, and the fingerprint on the last line, each line ending
// with one line feed (docs/spec/agent-roles.md#role-file).
func RoleFileContent(identifier, text string, files []string) string {
	body := text
	if !strings.HasSuffix(body, "\n") {
		body += "\n"
	}
	return roleFileFirstLine + "\n" + body + filesBlock(roleFilesHeading, files) + RoleFingerprint(identifier, text, files) + "\n"
}

// roleKoFileContent returns the content of role.ko.md: the Korean first line, the Korean text with one line feed at its end
// when it has none, the files block under the Korean heading, and the fingerprint of role.md, which is computed over the
// English text and the files (docs/spec/agent-roles.md#role-file).
func roleKoFileContent(identifier, text, ko string, files []string) string {
	body := ko
	if !strings.HasSuffix(body, "\n") {
		body += "\n"
	}
	return roleFileFirstLineKo + "\n" + body + filesBlock(roleFilesHeadingKo, files) + RoleFingerprint(identifier, text, files) + "\n"
}

// RoleTexts returns the texts of the handshake for the role file at roleFile, keyed by the names of the shared case file.
func RoleTexts(roleFile string) map[string]string {
	fill := func(text string) string { return strings.ReplaceAll(text, "<role file>", roleFile) }
	return map[string]string{
		"role_file_first_line": roleFileFirstLine,
		"identity":             fill(identityText),
		"change_message":       fill(changeMessageText),
		"reread_request":       fill(rereadRequestText),
		"first_message_suffix": firstMessageSuffixText,
		"files_heading":        roleFilesHeading,
	}
}

// checkSurface refuses a surface identifier that is empty, names a relative path part, or holds a control character. The role
// folder is named by the percent-encoding of the identifier (roleFolder), which encodes every separator, so the folder stays
// inside the configuration directory.
func checkSurface(surface string) error {
	if surface == "" || surface == "." || surface == ".." || strings.IndexFunc(surface, unicode.IsControl) >= 0 {
		return fmt.Errorf("surface %q holds a path part or a control character", surface)
	}
	return nil
}

// removeTemporary removes a temporary file of a failed write. A file that is already gone is not an error; any other failure is
// returned to the caller.
func removeTemporary(temporary string) error {
	if err := os.Remove(temporary); err != nil && !os.IsNotExist(err) {
		return err
	}
	return nil
}

// WriteRoleFile writes the role file of a surface and its Korean file role.ko.md atomically and returns the path of the role
// file. The folder of the surface is created with mode 0700. Leftover temporary files of earlier writes are removed before the
// write. Each content is written to a temporary file of mode 0600; role.md is renamed first and role.ko.md second, so a reader
// sees the earlier file or the new one whole. A write that the ordered change of a role drives stores the record between the
// two steps, so the change calls prepareRoleFile and commit itself (docs/spec/agent-roles.md#tab-role-state).
func WriteRoleFile(configDirectory, surface, identifier, text, ko string, files []string) (string, error) {
	prepared, err := prepareRoleFile(configDirectory, surface, identifier, text, ko, files)
	if err != nil {
		return "", err
	}
	if err := prepared.commit(); err != nil {
		return "", err
	}
	return prepared.rolePath, nil
}

// preparedRole is a write of the role files that holds both temporary files and renames them in its commit: step 1 of the
// ordered change of a role, whose step 3 the commit is (docs/spec/agent-roles.md#tab-role-state).
type preparedRole struct {
	folder, rolePath, koPath, roleTemporary, koTemporary string
}

// prepareRoleFile performs step 1 of the ordered change: it creates the folder of the surface, removes the leftover
// temporary files of earlier writes, and writes both contents to temporary files of mode 0600. A failure is refused with
// `role file <path>: write failed: <os error>` or the mode text, removes what it wrote, and stores nothing.
func prepareRoleFile(configDirectory, surface, identifier, text, ko string, files []string) (*preparedRole, error) {
	if err := checkSurface(surface); err != nil {
		return nil, err
	}
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	folder := roleFolder(configDirectory, surface)
	if err := system.CreatePrivateDirectories(folder); err != nil {
		return nil, writeFailed(folder, err)
	}
	leftovers, err := filepath.Glob(filepath.Join(folder, roleTempPattern))
	if err != nil {
		return nil, writeFailed(folder, err)
	}
	for _, leftover := range leftovers {
		if err := os.Remove(leftover); err != nil {
			return nil, writeFailed(leftover, err)
		}
	}
	prepared := &preparedRole{folder: folder, rolePath: filepath.Join(folder, roleFileName), koPath: filepath.Join(folder, roleKoFileName)}
	if prepared.roleTemporary, err = writeRoleTemporary(system, folder, prepared.rolePath, RoleFileContent(identifier, text, files)); err != nil {
		return nil, err
	}
	if prepared.koTemporary, err = writeRoleTemporary(system, folder, prepared.koPath, roleKoFileContent(identifier, text, ko, files)); err != nil {
		prepared.discard()
		return nil, err
	}
	return prepared, nil
}

// commit performs step 3 of the ordered change: role.md is renamed first and role.ko.md second. A failed rename removes the
// temporary files and is refused with `role file <path>: rename failed: <os error>`.
func (p *preparedRole) commit() error {
	if err := sokplatform.ReplaceFile(p.roleTemporary, p.rolePath); err != nil {
		return errors.Join(renameFailed(p.rolePath, err), p.discard())
	}
	if err := sokplatform.ReplaceFile(p.koTemporary, p.koPath); err != nil {
		return errors.Join(renameFailed(p.koPath, err), p.discard())
	}
	return nil
}

// discard removes the temporary files of a write that will not be committed. A file that is already gone is not an error.
func (p *preparedRole) discard() error {
	return errors.Join(removeTemporary(p.roleTemporary), removeTemporary(p.koTemporary))
}

// writeFailed states the refusal of a failed write step: `role file <path>: write failed: <os error>`
// (docs/spec/agent-roles.md#role-file).
func writeFailed(path string, err error) error {
	return fmt.Errorf("role file %s: write failed: %w", path, err)
}

// renameFailed states the refusal of a failed rename of a role file: `role file <path>: rename failed: <os error>`.
func renameFailed(path string, err error) error {
	return fmt.Errorf("role file %s: rename failed: %w", path, err)
}

// writeRoleTemporary writes content to a new temporary file in folder, checks its mode, closes it, and returns its path. A
// failure is refused with the write-failed text of the file that the temporary file replaces, or the mode text of the spec,
// and removes the temporary file. The mode is the mode that the platform reads at the path of the temporary file (FileMode), on
// Windows the view of its access list.
func writeRoleTemporary(system platform.Platform, folder, path, content string) (string, error) {
	// The temporary file is created with the private access of the platform, mode 0600 on macOS and Linux and the private access
	// list on Windows, whatever the access of the folder; its name holds 128 random bits, so no two writes name the same file.
	temporary := filepath.Join(folder, strings.Replace(roleTempPattern, "*", rand.Text(), 1))
	file, err := system.CreatePrivateFile(temporary)
	if err != nil {
		return "", writeFailed(path, err)
	}
	err = writeRoleContent(file, content)
	closeErr := file.Close()
	if err == nil && closeErr == nil {
		var mode uint32
		if mode, err = system.FileMode(temporary); err != nil {
			err = writeFailed(path, err)
		} else if mode&0o777 != 0o600 {
			err = fmt.Errorf("role file %s: mode %o is not 0600", path, mode&0o777)
		}
	}
	if err := errors.Join(err, closeErr); err != nil {
		return "", errors.Join(err, removeTemporary(temporary))
	}
	return temporary, nil
}

// writeRoleContent writes and syncs the content of a role to file.
func writeRoleContent(file *os.File, content string) error {
	if _, err := file.WriteString(content); err != nil {
		return err
	}
	return file.Sync()
}

// roleFolder returns the role folder of surface in the configuration directory: agents/<name>, where <name> is the RFC 3986
// percent-encoding of the surface identifier that keeps the unreserved characters (letters, digits, "-", ".", "_" and "~"), so a
// section or service surface identifier, which holds "/", names one folder and a tab identifier names itself
// (docs/spec/agent-roles.md#role-file). The standard library has no RFC 3986 encoder: url.PathEscape keeps ":" and url.QueryEscape
// writes a space as "+".
func roleFolder(configDirectory, surface string) string {
	const hex = "0123456789ABCDEF"
	var name strings.Builder
	for i := 0; i < len(surface); i++ {
		c := surface[i]
		if 'a' <= c && c <= 'z' || 'A' <= c && c <= 'Z' || '0' <= c && c <= '9' || c == '-' || c == '.' || c == '_' || c == '~' {
			name.WriteByte(c)
			continue
		}
		name.WriteByte('%')
		name.WriteByte(hex[c>>4])
		name.WriteByte(hex[c&15])
	}
	return filepath.Join(configDirectory, "agents", name.String())
}
