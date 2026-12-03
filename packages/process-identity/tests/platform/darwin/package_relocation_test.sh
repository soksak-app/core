#!/bin/sh
set -eu

package_root=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
install_root=$(mktemp -d "${TMPDIR:-/tmp}/soksak-process-identity-install.XXXXXX")
trap 'rm -rf "$install_root"' EXIT HUP INT TERM
install_root=$(CDPATH= cd -- "$install_root" && pwd)
npm pack --pack-destination "$install_root" > "$install_root/pack.log" 2>&1
tarball_name=$(node -e 'const { name, version } = require(process.argv[1]); process.stdout.write(`${name.replace(/^@/, "").replace(/\//g, "-")}-${version}.tgz`);' "$package_root/package.json")
tarball="$install_root/$tarball_name"
mkdir "$install_root/consumer"
npm install --prefix "$install_root/consumer" --no-audit --no-fund --no-save "$tarball" > "$install_root/install.log" 2>&1 || {
  cat "$install_root/install.log" >&2
  exit 1
}
package_dir=$(node -e 'const path = require("node:path"); const { createRequire } = require("node:module"); const localRequire = createRequire(path.join(process.argv[1], "package.json")); process.stdout.write(path.dirname(localRequire.resolve("@soksak/native-process-identity-darwin/package.json")));' "$install_root/consumer")
config_path="$package_dir/lib/pkgconfig"
flags=$(PKG_CONFIG_PATH="$config_path" pkg-config --cflags --libs soksak-process-identity)
printf '%s\n' "$flags" | grep -F -- "$package_dir/lib/pkgconfig/../../include" >/dev/null
printf '%s\n' "$flags" | grep -F -- "$package_dir/lib/pkgconfig/../../lib" >/dev/null
# The consumer compiles for the macOS minimum that the Cflags of the package declare.
printf '%s\n' "$flags" | grep -E -- '-mmacosx-version-min=[0-9]+\.[0-9]+' >/dev/null
clang -Wall -Werror -O2 \
  $(PKG_CONFIG_PATH="$config_path" pkg-config --cflags soksak-process-identity) \
  "$package_root/tests/platform/darwin/package_consumer_test.m" \
  $(PKG_CONFIG_PATH="$config_path" pkg-config --libs soksak-process-identity) \
  -o "$install_root/consumer_test"
"$install_root/consumer_test"
if strings -a "$package_dir/lib/libsoksak-process-identity.a" | grep -F -e sp_process_copy_check_in_information -e SOKSAK_FAULT_PROCESS_IDENTITY >/dev/null; then
  printf 'FAIL: the package exports the native test seam or its fault point\n' >&2
  exit 1
fi
if otool -L "$install_root/consumer_test" | grep -F "$package_dir" >/dev/null; then
  printf 'FAIL: linked executable retains a runtime dependency on the installed package path\n' >&2
  exit 1
fi
printf 'PASS: packed package installs, relocates pkg-config paths, and statically links a consumer\n'
