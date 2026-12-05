package platform

// The application folder of Linux and its gzip tar release (docs/spec/installation.md#application-forms).

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"path/filepath"
	"slices"
	"strings"
)

// Application is the name of the application in a release, and OtherApplication the name of another application beside it.
const (
	Application      = "soksak"
	OtherApplication = "other"
)

// Declaration is the file of an application that declares it: the file version.
func Declaration(application string) string { return filepath.Join(application, "version") }

// ExecutableFolder is the folder that holds the executables of an application: the application folder itself.
func ExecutableFolder(application string) string { return application }

// VersionDeclaration is the text of a version file that declares the version.
func VersionDeclaration(version string) string { return version + "\n" }

// ReleaseExtension is the extension of the release file.
const ReleaseExtension = "tar.gz"

// DeclarationPath is the slash-separated path of the declaration inside an application.
const DeclarationPath = "version"

// ExecutablePath is the slash-separated path of the executable `sok-<host>` inside an application.
func ExecutablePath(host string) string { return "sok-" + host }

// Release is the gzip tar of an application whose files are the bodies by their slash-separated path inside the application,
// with the entry `soksak/`; a file whose name begins with sok has mode 0755.
func Release(files map[string]string) ([]byte, error) {
	var buffer bytes.Buffer
	zipped := gzip.NewWriter(&buffer)
	writer := tar.NewWriter(zipped)
	if err := writer.WriteHeader(&tar.Header{Typeflag: tar.TypeDir, Name: Application + "/", Mode: 0o755}); err != nil {
		return nil, err
	}
	names := make([]string, 0, len(files))
	for name := range files {
		names = append(names, name)
	}
	slices.Sort(names)
	for _, name := range names {
		mode := int64(0o644)
		if strings.HasPrefix(filepath.Base(name), "sok") {
			mode = 0o755
		}
		header := &tar.Header{Typeflag: tar.TypeReg, Name: Application + "/" + name, Mode: mode, Size: int64(len(files[name]))}
		if err := writer.WriteHeader(header); err != nil {
			return nil, err
		}
		if _, err := writer.Write([]byte(files[name])); err != nil {
			return nil, err
		}
	}
	if err := writer.Close(); err != nil {
		return nil, err
	}
	if err := zipped.Close(); err != nil {
		return nil, err
	}
	return buffer.Bytes(), nil
}

// UnreadableLocationError is the start of the error of an apply whose running application does not exist: the folder of the
// executable is no application folder, so the apply fails before it reads the location.
func UnreadableLocationError(_, executable string) string {
	return "application update: " + executable + " does not run from an application bundle"
}
