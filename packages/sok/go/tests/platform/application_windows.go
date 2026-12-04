package platform

// Windows has no application form of the application update, so the checks that build one fail with the reason.

import "errors"

const (
	Application      = "soksak"
	OtherApplication = "other"
)

const notImplemented = "the application form is not implemented on windows"

func ApplicationName(string) string { panic(notImplemented) }

func Declaration(string) string { panic(notImplemented) }

func ExecutableFolder(string) string { panic(notImplemented) }

func VersionDeclaration(string) string { panic(notImplemented) }

const ReleaseExtension = "zip"

func Release(map[string]string) ([]byte, error) { return nil, errors.New(notImplemented) }

const DeclarationPath = ""

func ExecutablePath(string) string { panic(notImplemented) }
