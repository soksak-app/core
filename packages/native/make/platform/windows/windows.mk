# The rules of packages/native on Windows, which make/platform/platform.mk of the repository includes at the end of the Makefile
# (docs/spec/hosts.md#structure-checks).

# packages/native has no Windows implementation: the Windows hosts call the system through the Windows API of their languages and
# load no library of this package (docs/spec/hosts.md#windows-state). build therefore builds nothing and says so, and the targets
# that build or run the native tests of a system fail with the reason. make reports both itself, so the recipes need no shell.
build:
	@echo packages/native builds nothing on windows: the Windows hosts load no native library

test repeat repeat-suite build-test build-host-test:
	$(error $@ is not implemented on windows: packages/native has no Windows implementation)
