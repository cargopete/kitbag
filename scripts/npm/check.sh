#!/bin/sh
# Builds the npm packages from the published release matching Cargo.toml, packs them, installs the
# main package and this platform's package from the tarballs into a clean dir, and runs `npx kitbag`.
# Skips (exit 0) when v$VERSION has no published release yet, e.g. on a version-bump PR.
#   sh scripts/npm/check.sh        (needs node, npm and an authenticated gh)
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n1)
if ! gh release view "v$version" >/dev/null 2>&1; then
  echo "::notice::npm wrapper check skipped: no published release v$version yet"
  exit 0
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
gh release download "v$version" --dir "$work/assets" --pattern 'kitbag-*'
node "$root/scripts/npm/build.mjs" --version "$version" --assets "$work/assets" --out "$work/dist"

key=$(node -p 'process.platform + "-" + process.arch')
[ -d "$work/dist/kitbag-$key" ] || { echo "no platform package for $key" >&2; exit 1; }
mkdir "$work/tgz"
(cd "$work/dist/kitbag" && npm pack --dry-run && npm pack --pack-destination "$work/tgz")
for d in "$work"/dist/kitbag-*/; do (cd "$d" && npm pack --dry-run >/dev/null && echo "packs: $(basename "$d")"); done
(cd "$work/dist/kitbag-$key" && npm pack --pack-destination "$work/tgz")

mkdir "$work/app" && cd "$work/app"
npm init -y >/dev/null
npm install --no-audit --no-fund "$work"/tgz/*.tgz
npx --no-install kitbag --help
got=$(npx --no-install kitbag --version)
echo "$got"
[ "$got" = "kitbag $version" ] || { echo "expected 'kitbag $version'" >&2; exit 1; }

# No platform package installed: the shim must fail clearly, not crash.
mkdir "$work/bare" && cd "$work/bare"
npm init -y >/dev/null
npm install --no-audit --no-fund --omit=optional "$work"/tgz/kitbag-[0-9]*.tgz >/dev/null 2>&1 || true
set +e
npx --no-install kitbag --help
code=$?
set -e
[ "$code" -eq 1 ] || { echo "expected exit 1 without a platform package, got $code" >&2; exit 1; }
