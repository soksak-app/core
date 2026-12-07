# The variables of packages/process-identity on Windows, which make/platform/platform.mk of the repository includes
# (docs/spec/hosts.md#structure-checks). The package builds and tests nothing on Windows.

PROCESS_IDENTITY_TESTS :=
test-recipe = @echo "$@ is not implemented on windows" >&2; exit 1
prepare-recipe = @echo "$(notdir $(CURDIR)): package.json declares os darwin, so prepare builds nothing on $(SYSTEM)"
