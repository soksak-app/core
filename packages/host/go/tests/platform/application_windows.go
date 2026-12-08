package platform

// The application folder of Windows and its zip release (docs/spec/installation.md#application-forms).

import (
	"archive/zip"
	"bytes"
	"path/filepath"
	"slices"
)

// Application is the name of the application in a release, and OtherApplication the name of another application beside it.
const (
	Application      = "soksak"
	OtherApplication = "other"
)

// Declaration is the file of an application that declares it: the file version, as on Linux.
func Declaration(application string) string { return filepath.Join(application, "version") }

// ExecutableFolder is the folder that holds the executables of an application: the application folder itself.
func ExecutableFolder(application string) string { return application }

// VersionDeclaration is the text of a version file that declares the version.
func VersionDeclaration(version string) string { return version + "\n" }

// ReleaseExtension is the extension of the release file.
const ReleaseExtension = "zip"

// DeclarationPath is the slash-separated path of the declaration inside an application.
const DeclarationPath = "version"

// ExecutablePath is the slash-separated path of the executable `sok-<host>.exe` inside an application.
func ExecutablePath(host string) string { return "sok-" + host + ".exe" }

// Release is the zip of an application whose files are the bodies by their slash-separated path inside the application, with the
// entry `soksak/`; Windows keeps no file modes, so the entries carry none.
func Release(files map[string]string) ([]byte, error) {
	var buffer bytes.Buffer
	writer := zip.NewWriter(&buffer)
	if _, err := writer.Create(Application + "/"); err != nil {
		return nil, err
	}
	names := make([]string, 0, len(files))
	for name := range files {
		names = append(names, name)
	}
	slices.Sort(names)
	for _, name := range names {
		entry, err := writer.Create(Application + "/" + name)
		if err != nil {
			return nil, err
		}
		if _, err := entry.Write([]byte(files[name])); err != nil {
			return nil, err
		}
	}
	if err := writer.Close(); err != nil {
		return nil, err
	}
	return buffer.Bytes(), nil
}

// UnreadableLocationError is the start of the error of an apply whose running application does not exist: the folder of the
// executable is no application folder, so the apply fails before it reads the location.
func UnreadableLocationError(_, executable string) string {
	return "application update: " + executable + " does not run from an application bundle"
}
