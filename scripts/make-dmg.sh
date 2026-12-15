#!/bin/bash
# Build the optimized app and package it as a drag-to-Applications disk image.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
UPDATE_CASK=0
for arg in "$@"; do
    case "$arg" in
        --update-cask) UPDATE_CASK=1 ;;
        *) printf 'Usage: %s [--update-cask]\n' "$0" >&2; exit 2 ;;
    esac
done
"$ROOT/scripts/build-app.sh" --release

DMG="$ROOT/target/DooTube.dmg"
STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT
/usr/bin/ditto "$ROOT/target/release/DooTube.app" "$STAGING/DooTube.app"
ln -s /Applications "$STAGING/Applications"
rm -f "$DMG"
/usr/bin/hdiutil create -volname DooTube -srcfolder "$STAGING" -fs HFS+ -format UDZO -ov "$DMG"
/usr/bin/hdiutil verify "$DMG"
if (( UPDATE_CASK )); then
    SPARKLE="$("$ROOT/scripts/sparkle.sh")"
    FEED="$STAGING/feed"
    mkdir "$FEED"
    ln "$DMG" "$FEED/DooTube.dmg" || cp "$DMG" "$FEED/DooTube.dmg"
    VERSION="$(plutil -extract CFBundleVersion raw "$ROOT/target/release/DooTube.app/Contents/Info.plist")"
    awk -v version="$VERSION" '$1=="##" { if (found) exit; found=($2==version); next } found && NF {print}' \
        "$ROOT/CHANGELOG.md" > "$FEED/DooTube.txt"
    test -s "$FEED/DooTube.txt"
    "$SPARKLE/bin/generate_appcast" --account com.dootube.app --embed-release-notes \
        --download-url-prefix "https://github.com/Grabbitz/DooTube/releases/download/v$VERSION/" "$FEED"
    "$SPARKLE/bin/sign_update" --account com.dootube.app --verify "$FEED/appcast.xml"
    mv "$FEED/appcast.xml" "$ROOT/target/appcast.xml"
fi
(cd "$(dirname "$DMG")" && shasum -a 256 DooTube.dmg > DooTube.dmg.sha256)
SHA="$(cut -d' ' -f1 "$DMG.sha256")"
VERSION="$(cargo metadata --locked --no-deps --format-version 1 \
    --manifest-path "$ROOT/Cargo.toml" | \
    /usr/bin/plutil -extract packages.0.version raw -o - -)"
if [[ "$UPDATE_CASK" == 1 && -f "$ROOT/Casks/dootube.rb" ]]; then
    /usr/bin/sed -i '' -E \
        -e "s/^  version \".*\"/  version \"$VERSION\"/" \
        -e "s/^  sha256 .*/  sha256 \"$SHA\"/" \
        "$ROOT/Casks/dootube.rb"
    echo "Updated $ROOT/Casks/dootube.rb (version $VERSION, sha256 $SHA)"
fi
cat "$DMG.sha256"
echo "Cask version: $VERSION | sha256: $SHA"
echo "$DMG"
