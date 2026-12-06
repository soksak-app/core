# The variables of packages/process-identity on Linux, which make/platform/platform.mk of the repository includes
# (docs/spec/hosts.md#structure-checks).

CFLAGS := -std=c11 -Wall -Werror -O2
FRAMEWORKS :=
MINIMUM :=
DESCRIPTION := Linux process display identity
# The contract, the public header, is in include/; the Linux implementation and its tests are in platform/linux/.
PLATFORM := src/platform/linux
PLATFORM_TESTS := tests/platform/linux
SOURCE := $(PLATFORM)/process_identity.c
HEADERS := include/soksak_process_identity.h
TEST_LIBRARIES :=
# Linux has no relocation test: it installs the packed package, which declares os darwin.
PROCESS_IDENTITY_TESTS := test-process-identity
test-recipe =
# The prepare script states that the package declares os darwin and builds nothing.
prepare-recipe = @echo "$(notdir $(CURDIR)): package.json declares os darwin, so prepare builds nothing on $(SYSTEM)"
