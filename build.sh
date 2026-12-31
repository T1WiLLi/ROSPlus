#!/bin/bash
# Start as a regular WSL user. Only the filesystem assembly needs sudo.
set -euo pipefail
project=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/rsos-build.XXXXXXXX)
echo "Build directory: $work"
cd "$work"
mkdir .github
cp "$project/.github/release-signers" .github/
cp "$project"/{rsp-watch@.service,rsp-rescue.service,rsp-rescue.timer} .
cp -r "$project/network" "$project/tests" .
cp -r "$project"/{src,lib,assets,build.rs,Cargo.toml,Cargo.lock,rsos.example.toml,kernel.sh,bootstrap.sh,image.sh,smoke.sh,profile.sh,install-rsp.sh,grow-root.sh,rsp-admin,rsp-manage} .
if ! command -v aarch64-linux-gnu-gcc >/dev/null; then
    # Avoid replacing gcc-multilib on the host.
    mkdir toolchain
    (cd toolchain && apt-get download gcc-aarch64-linux-gnu gcc-13-aarch64-linux-gnu &&
        for deb in *.deb; do dpkg-deb -x "$deb" .; done)
    ln -s /usr/aarch64-linux-gnu toolchain/usr/aarch64-linux-gnu
    ln -s /usr/libexec/gcc-cross/aarch64-linux-gnu/13/cc1 toolchain/usr/libexec/gcc-cross/aarch64-linux-gnu/13/cc1
    cp -as --update=none /usr/lib/gcc-cross/aarch64-linux-gnu/13/. toolchain/usr/lib/gcc-cross/aarch64-linux-gnu/13/
    export PATH="$work/toolchain/usr/bin:$PATH"
fi
cargo test --locked
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=aarch64-linux-gnu-gcc cargo build --locked --release --target aarch64-unknown-linux-musl
bash kernel.sh
sudo unshare -m bash bootstrap.sh
sudo bash image.sh
sudo bash smoke.sh
mkdir -p "$project/dist"
cp ROSPlus.img ROSPlus.img.sha256 linux/.config "$project/dist/"
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
out="$project/dist/v$version"
mkdir -p "$out"
bash "$project/stage-kernel.sh" "$out"
cp target/aarch64-unknown-linux-musl/release/rsp "$out/"
xz -T4 -3 -c ROSPlus.img > "$out/ROSPlus.img.xz"
xz -t "$out/ROSPlus.img.xz"
echo "Image copied. Build directory retained for diagnostics: $work"
