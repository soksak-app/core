#!/bin/sh
# link-install.sh <checkout>: links each node_modules of this checkout, the root and each workspace project of pnpm-workspace.yaml, to the
# same folder of <checkout>, a checkout of the same pnpm-lock.yaml, so a worktree runs its checks and its hooks without an install of its
# own (#F2151). It refuses a checkout of another lockfile, links only the folders that <checkout> has, keeps a node_modules of this
# checkout that is a folder, and changes nothing on a second run. The links resolve the workspace packages (@soksak/plugin-api, soksak,
# ...) to <checkout>, so a linked checkout runs its hooks, which read only the kit, but its tests run the packages of <checkout>: a
# worktree that runs tests takes its own install, `pnpm install --offline --frozen-lockfile`, which links the shared store in a second.
set -u
root=$(git rev-parse --show-toplevel) || exit 1
source=${1:?usage: scripts/link-install.sh <checkout of the same lockfile>}
source=$(cd "$source" && pwd -P) || exit 1
[ "$source" = "$(cd "$root" && pwd -P)" ] && { echo "link-install: $source is this checkout" >&2; exit 1; }
cmp -s "$root/pnpm-lock.yaml" "$source/pnpm-lock.yaml" || {
  echo "link-install: $source has another pnpm-lock.yaml than $root; link only a checkout of the same lockfile" >&2
  exit 1
}
[ -d "$source/node_modules" ] || { echo "link-install: $source has no install: run pnpm install --frozen-lockfile there" >&2; exit 1; }
(cd "$source" && find . -name .git -prune -o -name node_modules -type d -print -prune) | while read -r folder; do
  folder=${folder#./}
  target="$source/$folder"
  link="$root/$folder"
  [ -d "$(dirname "$link")" ] || continue
  if [ -L "$link" ]; then
    [ "$(readlink "$link")" = "$target" ] && continue
    rm "$link" || exit 1
  elif [ -e "$link" ]; then
    continue
  fi
  ln -s "$target" "$link" || exit 1
done
