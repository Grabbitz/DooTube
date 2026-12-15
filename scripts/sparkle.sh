#!/bin/bash
# Print the location of a verified Sparkle distribution for packaging and signing.
set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
VERSION=2.11.0
SHA=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
DIR="$ROOT/target/sparkle-$VERSION"
mkdir -p "$DIR"
cd "$DIR"
if [[ ! -f release.tar.xz ]]; then
    curl -fsSL "https://github.com/sparkle-project/Sparkle/releases/download/$VERSION/Sparkle-$VERSION.tar.xz" -o release.tmp
    mv release.tmp release.tar.xz
fi
echo "$SHA  release.tar.xz" | shasum -a 256 -c - >&2
tar xf release.tar.xz Sparkle.framework LICENSE bin
printf '%s\n' "$DIR"
