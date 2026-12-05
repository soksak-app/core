//go:build !darwin && !linux

package platform

// This operating system has no application form of the application update, so the checks that build one fail with the reason.

import (
	"errors"
	"runtime"
)

const (
	Application      = "soksak"
	OtherApplication = "other"
)

func applicationNotImplemented() string {
	return "the application form is not implemented on " + runtime.GOOS
}

func Declaration(string) string { panic(applicationNotImplemented()) }

func ExecutableFolder(string) string { panic(applicationNotImplemented()) }

func VersionDeclaration(string) string { panic(applicationNotImplemented()) }

const ReleaseExtension = "zip"

const DeclarationPath = ""

func ExecutablePath(string) string { panic(applicationNotImplemented()) }

func Release(map[string]string) ([]byte, error) { return nil, errors.New(applicationNotImplemented()) }

func UnreadableLocationError(string, string) string { panic(applicationNotImplemented()) }
