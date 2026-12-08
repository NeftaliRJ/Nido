#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -sm)" == 'Darwin arm64' ]] || { echo 'Se requiere macOS sobre Apple Silicon.' >&2; exit 1; }
cargo build --release --locked
app=build/Nido.app
mkdir -p "$app/Contents/"{MacOS,Resources}
cp assets/Nido.icns "$app/Contents/Resources/Nido.icns"
cp macos/Info.plist "$app/Contents/Info.plist"
cp -R Localization/*.lproj "$app/Contents/Resources/"
clang -fobjc-arc -mmacosx-version-min=13.0 -framework Cocoa -framework UniformTypeIdentifiers macos/Nido.m -o "$app/Contents/MacOS/Nido"
cp "${CARGO_TARGET_DIR:-target}/release/nido" "$app/Contents/Resources/nido"
codesign -fs - --entitlements macos/hv.plist "$app/Contents/Resources/nido"
if [[ -x build/engine/qemu-system-aarch64 ]]; then
    mkdir -p "$app/Contents/Helpers"
    cp build/engine/qemu-system-aarch64 "$app/Contents/Helpers/"
    engine="$app/Contents/Helpers/qemu-system-aarch64"
    # Unrelocated Homebrew bottles can retain the build-time install name.
    placeholder='@@HOMEBREW_PREFIX@@/opt/libslirp/lib/libslirp.0.dylib'
    if otool -L "$engine" | grep -F "$placeholder" >/dev/null; then
        install_name_tool -change "$placeholder" '@rpath/libslirp.0.dylib' "$engine"
    fi
    codesign -fs - --entitlements macos/hv.plist "$engine"
    "$engine" --version >/dev/null
fi
codesign -fs - "$app"
codesign --verify --deep --strict "$app"
echo "$PWD/$app"
