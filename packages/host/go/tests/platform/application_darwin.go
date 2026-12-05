package platform

// The application bundle of macOS and its zip release (docs/spec/installation.md#application-forms).

import (
	"archive/zip"
	"bytes"
	"fmt"
	"path/filepath"
)

// Application is the name of the application in a release, and OtherApplication the name of another application beside it.
const (
	Application      = "soksak.app"
	OtherApplication = "other.app"
)

// Declaration is the file of an application that declares it: Contents/Info.plist.
func Declaration(application string) string {
	return filepath.Join(application, "Contents", "Info.plist")
}

// ExecutableFolder is the folder that holds the executables of an application: Contents/MacOS.
func ExecutableFolder(application string) string {
	return filepath.Join(application, "Contents", "MacOS")
}

// VersionDeclaration is the text of an Info.plist that declares the version.
func VersionDeclaration(version string) string {
	return fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>%s</string></dict></plist>`, version)
}

// ReleaseExtension is the extension of the release file.
const ReleaseExtension = "zip"

// DeclarationPath is the slash-separated path of the declaration inside an application.
const DeclarationPath = "Contents/Info.plist"

// ExecutablePath is the slash-separated path of the executable `sok-<host>` inside an application.
func ExecutablePath(host string) string { return "Contents/MacOS/sok-" + host }

// Release is the zip of an application whose files are the bodies by their slash-separated path inside the application.
func Release(files map[string]string) ([]byte, error) {
	var buffer bytes.Buffer
	writer := zip.NewWriter(&buffer)
	for name, body := range files {
		file, err := writer.Create(Application + "/" + name)
		if err != nil {
			return nil, err
		}
		if _, err := file.Write([]byte(body)); err != nil {
			return nil, err
		}
	}
	if err := writer.Close(); err != nil {
		return nil, err
	}
	return buffer.Bytes(), nil
}

// UnreadableLocationError is the start of the error of an apply whose running application, which does not exist, holds the
// executable: the platform cannot read the original location of the bundle.
func UnreadableLocationError(application, _ string) string {
	return "application update: " + application + ": cannot read the original location of the bundle: SecTranslocateIsTranslocatedURL: "
}
