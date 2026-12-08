#!/bin/bash
# Build the Cocoa window used by Nido, keeping upstream sources out of Git.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
mkdir -p build/engine .cache
fetch() {
    local file=$1 url=$2 sha=$3
    if [[ ! -f .cache/$file ]]; then
        local part
        part=$(mktemp ".cache/$file.XXXXXX")
        curl --fail --location --retry 2 "$url" -o "$part"
        printf '%s  %s\n' "$sha" "$part" | shasum -a 256 -c -
        mv "$part" ".cache/$file"
    fi
    printf '%s  %s\n' "$sha" ".cache/$file" | shasum -a 256 -c -
}
fetch qemu-11.1.4.tar.xz https://download.qemu.org/qemu-11.1.4.tar.xz 2ec793f6eb71425797906837e05f7539df2ba580810d5bcfcbb06f2dc9b07458
fetch spice-protocol-0.14.5.tar.xz https://www.spice-space.org/download/releases/spice-protocol-0.14.5.tar.xz baf58449f6e89d19f475899ad5fb9196fdc46c03cc53233f4e39cf2978f9cff7
scratch=$(mktemp -d "$root/build/engine-src.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
tar -xf .cache/qemu-11.1.4.tar.xz -C "$scratch"
tar -xf .cache/spice-protocol-0.14.5.tar.xz -C "$scratch"
src="$scratch/qemu-11.1.4"
patch -d "$src" -p1 < macos/nido-cocoa.patch
meson setup "$scratch/headers-build" "$scratch/spice-protocol-0.14.5" --prefix="$scratch/headers"
meson install -C "$scratch/headers-build"
export PKG_CONFIG_PATH="$scratch/headers/share/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
mkdir "$scratch/qemu-build"
cd "$scratch/qemu-build"
"$src/configure" --target-list=aarch64-softmmu --enable-hvf --enable-cocoa \
    --enable-slirp --enable-spice-protocol --disable-docs --disable-tools --disable-guest-agent
ninja qemu-system-aarch64
cp qemu-system-aarch64 "$root/build/engine/"
