#!/bin/sh
# Only the two-partition ROSPlus microSD layout is supported.
set -eu
export LC_ALL=C PATH=/usr/sbin:/usr/bin:/sbin:/bin
dev=/dev/mmcblk0
root=/dev/mmcblk0p2
sys=/sys/block/mmcblk0
test "$(findmnt -nro MAJ:MIN /)" = "$(cat "$sys/mmcblk0p2/dev")"
test "$(findmnt -no FSTYPE /)" = ext4
test "$(cat "$sys/queue/logical_block_size")" = 512
test "$(cat "$sys/mmcblk0p1/start")" = 8192
test "$(cat "$sys/mmcblk0p1/size")" = 262144
test "$(cat "$sys/mmcblk0p2/start")" = 270336
test "$(sfdisk --disk-id "$dev")" = 0x52534f53
test "$(sfdisk --part-type "$dev" 2)" = 83
test "$(sfdisk -d "$dev" | grep -c '^/dev/')" = 2
total=$(cat "$sys/size")
size=$((total-270336))
test "$total" -lt 4294967296
current=$(cat "$sys/mmcblk0p2/size")
test "$size" -ge "$current"
if [ "$current" -lt "$size" ]; then
    test "$current" = 3145728
    mkdir -p /var/lib/rsos
    backup=/var/lib/rsos/original-layout.sfdisk
    if [ ! -e "$backup" ]; then sfdisk -d "$dev" >"$backup"; fi
    sync
    printf 'start=270336, size=%s, type=83\n' "$size" |
        sfdisk --no-reread --no-tell-kernel --wipe never --wipe-partitions never -N 2 "$dev"
    sync
    partx --update --nr 2 "$dev"
fi
test "$(cat "$sys/mmcblk0p2/size")" = "$size"
test "$(cat "$sys/mmcblk0p2/start")" = 270336
resize2fs "$root"
df -h /
