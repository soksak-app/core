#!/bin/sh
set -eu

package_root=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
install_root=$(mktemp -d "${TMPDIR:-/tmp}/soksak-process-identity-install.XXXXXX")
trap 'rm -rf "$install_root"' EXIT HUP INT TERM
install_root=$(CDPATH= cd -- "$install_root" && pwd)
# The release packs the package with pnpm, and the consumers of the package install it with pnpm, which stores it under
# node_modules/.pnpm/ and links it into node_modules/@soksak/. The consumer project declares the packageManager of the repository.
pnpm --dir "$package_root" pack --pack-destination "$install_root" > "$install_root/pack.log" 2>&1 || {
  cat "$install_root/pack.log" >&2
  exit 1
}
tarball_name=$(node -e 'const { name, version } = require(process.argv[1]); process.stdout.write(`${name.replace(/^@/, "").replace(/\//g, "-")}-${version}.tgz`);' "$package_root/package.json")
tarball="$install_root/$tarball_name"
mkdir "$install_root/consumer"
node -e 'const fs = require("node:fs"); const [packagePath, rootPath, tarball, consumer] = process.argv.slice(1); const { name } = require(packagePath); const { packageManager } = require(rootPath); if (!packageManager) throw new Error(`${rootPath} declares no packageManager`); fs.writeFileSync(`${consumer}/package.json`, `${JSON.stringify({ name: "consumer", private: true, packageManager, dependencies: { [name]: `file:${tarball}` } }, null, 2)}\n`);' \
  "$package_root/package.json" "$package_root/../../package.json" "$tarball" "$install_root/consumer"
# A consumer project without a lockfile writes one, so the install names --no-frozen-lockfile, which pnpm otherwise sets under CI.
(cd "$install_root/consumer" && pnpm install --no-frozen-lockfile) > "$install_root/install.log" 2>&1 || {
  cat "$install_root/install.log" >&2
  exit 1
}
package_dir=$(node -e 'const path = require("node:path"); const { createRequire } = require("node:module"); const localRequire = createRequire(path.join(process.argv[1], "package.json")); process.stdout.write(path.dirname(localRequire.resolve(`${require(process.argv[2]).name}/package.json`)));' "$install_root/consumer" "$package_root/package.json")
case "$package_dir" in
  "$install_root/consumer/node_modules/.pnpm/"*) ;;
  *)
    printf 'FAIL: the consumer resolves the package at %s, not in the virtual store of pnpm %s\n' "$package_dir" "$install_root/consumer/node_modules/.pnpm/" >&2
    exit 1
    ;;
esac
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
