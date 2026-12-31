#!/bin/sh
# Install on the mounted ROSPlus root partition, never on the WSL root.
set -eu
test "$#" = 1 || { echo "Usage: sudo sh migrate-041.sh /mnt/rosplus-root" >&2; exit 2; }
cd "$(dirname "$0")"
r=$(realpath -e -- "$1")
test "$r" != /
mountpoint -q "$r"
test "$(findmnt -n -o FSTYPE --target "$r")" = ext4
test "$(id -u)" = 0
dir="$r/usr/local/lib/rosplus"
test -x "$dir/admin"
test -x "$r/usr/local/bin/rsp-login"
test -f "$r/etc/ssh/rsos_keys"
test -f "$r/etc/sudoers.d/rsos"
grep -Fq '/usr/local/lib/rosplus/admin' "$r/etc/sudoers.d/rsos"
test "$(realpath -e "$dir")" = "$dir"
test ! -L "$dir/admin"
test ! -e "$dir/admin.before-041"
owner=$(awk '/NOPASSWD: \/usr\/local\/lib\/rosplus\/admin$/ {print $1}' "$r/etc/sudoers.d/rsos")
case "$owner" in ''|root|*[!a-zA-Z0-9_-]*) exit 2;; esac
test -d "$r/home/$owner"
units="$r/etc/systemd/system"
test "$(realpath -e "$units/multi-user.target.wants")" = "$units/multi-user.target.wants"
test ! -e "$units/rsp-watch@.service"
test ! -L "$units/rsp-watch@.service"
test ! -e "$units/multi-user.target.wants/rsp-watch@$owner.service"
test ! -L "$units/multi-user.target.wants/rsp-watch@$owner.service"
sh -n rsp-manage
sh -n rsp-admin
stage=$(mktemp -d "$dir/.upgrade.XXXXXXXX")
trap 'rm -f "$stage/admin" "$stage/manage"; rmdir "$stage"' EXIT
install -m755 rsp-manage "$stage/manage"
install -m755 rsp-admin "$stage/admin"
ln "$dir/admin" "$dir/admin.before-041"
mv -Tf "$stage/manage" "$dir/manage"
mv -Tf "$stage/admin" "$dir/admin"
install -m644 rsp-watch@.service "$units/rsp-watch@.service"
ln -s ../rsp-watch@.service "$units/multi-user.target.wants/rsp-watch@$owner.service"
sync -f "$dir"
echo "ROSPlus admin 0.4.1 installed."
