#!/bin/bash
# Collect a new kernel and its matching module tree for the signed tryboot package.
set -euo pipefail
out=$(realpath -m "${1:?output directory}")
version=$(cat linux/include/config/kernel.release)
[[ "$version" =~ ^[0-9][a-zA-Z0-9.+_-]*$ ]]
src="modules/lib/modules/$version"
test -s "$src/modules.dep"
mkdir -p "$out/kernel/modules"
cp linux/arch/arm64/boot/Image "$out/kernel/"
cp linux/arch/arm64/boot/dts/broadcom/bcm2711-rpi-4-b.dtb "$out/kernel/board.dtb"
(cd "$src" && find . -type f -size +0c -print0 | xargs -0 cp --parents -t "$out/kernel/modules")
printf '%s\n' "$version" >"$out/kernel-release"
