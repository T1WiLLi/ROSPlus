#!/bin/bash
# One offline upgrade from the original Pi. Requires a mounted ROSPlus root.
set -euo pipefail
cd "$(dirname "$0")"
test "$#" = 1 || { echo "Usage: sudo bash migrate-042.sh /mnt/rosplus-root"; exit 2; }
root=$(realpath -e -- "$1")
test "$root" != /
test "$EUID" = 0
mountpoint -q "$root"
test "$(findmnt -n -o FSTYPE --target "$root")" = ext4
grep -q '^PARTUUID=52534f53-02 / ext4 ' "$root/etc/fstab"
test "$(stat -c %d "$root")" != "$(stat -c %d /)"
test -x "$root/usr/local/bin/rsp-login"
test -x "$root/usr/local/lib/rosplus/admin"
test -f "$root/etc/ssh/rsos_keys"
test -f "$root/etc/sudoers.d/rsos"
owner=$(awk '/NOPASSWD: \/usr\/local\/lib\/rosplus\/admin$/ {print $1}' "$root/etc/sudoers.d/rsos")
[[ $owner =~ ^[a-z][a-z0-9_-]{0,30}$ && $owner != root ]]
grep -q "^$owner:.*:/usr/local/bin/rsp-login$" "$root/etc/passwd"
test -d "$root/home/$owner"
for d in usr/local/bin usr/local/lib/rosplus etc/ssh etc/sudoers.d etc/systemd/system etc var/lib; do
    test "$(realpath -e "$root/$d")" = "$root/$d"
done
test ! -L "$root/etc/rosplus"
test ! -L "$root/etc/systemd/system/timers.target.wants"
test ! -L "$root/etc/systemd/system/multi-user.target.wants"
backup="$root/var/lib/rosplus-before-042"
test ! -e "$backup"
test ! -L "$backup"
stage=$(mktemp -d "$root/.rsp042.XXXXXXXX")
trap 'rm -rf --one-file-system -- "$stage"' EXIT
files=(rsp rsp-system rsp-admin rsp-manage rsp-watch@.service rsp-rescue.service rsp-rescue.timer)
for f in "${files[@]}" SHA256SUMS SHA256SUMS.sig; do install -m600 "dist/0.4.2/$f" "$stage/$f"; done
cd "$stage"
awk '$1=="ssh-ed25519" {print "rosplus",$1,$2;exit}' "$root/etc/ssh/rsos_keys" > signers
ssh-keygen -Y verify -I rosplus -f signers -n rosplus-bootstrap-042 -s SHA256SUMS.sig < SHA256SUMS
sha256sum -- "${files[@]}" | cmp - SHA256SUMS
sh -n rsp-admin
sh -n rsp-manage
for f in rsp rsp-system; do test "$(od -An -tx1 -j18 -N2 "$f"|tr -d ' ')" = b700; done
printf '%s ALL=(root) NOPASSWD: /usr/local/lib/rosplus/system\n' "$owner" > sudoers
chmod 440 sudoers
visudo -cf sudoers
printf 'ROSPlus 0.4.2\n' > release
install -d -m700 "$backup"
install -d -m755 "$root/etc/rosplus"
units=etc/systemd/system
install -d -m755 "$root/$units/timers.target.wants" "$root/$units/multi-user.target.wants"
undo(){
    trap - ERR INT TERM
    while read -r path; do
        if test -f "$backup/$path"; then
            cp -aT "$backup/$path" "$root/$path"
        else
            rm -f -- "$root/$path"
        fi
    done < "$backup/paths"
    echo "Migration failed, files restored. Inspect $backup." >&2
    exit 1
}
put(){
    local path=$2
    if test -L "$root/$path" || test "$(realpath -e "$(dirname "$root/$path")")" != "$(dirname "$root/$path")"; then return 1; fi
    if test -e "$root/$path"; then
        test -f "$root/$path"
        mkdir -p "$backup/$(dirname "$path")"
        cp -a "$root/$path" "$backup/$path"
    fi
    install -m "$3" "$1" next
    echo "$path" >>"$backup/paths"
    mv -Tf next "$root/$path"
}
link(){
    local dest="$units/$1"
    if test -L "$root/$dest"; then test "$(readlink "$root/$dest")" = "$2"; return; fi
    test ! -e "$root/$dest"
    echo "$dest" >>"$backup/paths"
    ln -s "$2" "$root/$dest"
}
touch "$backup/paths"
set -E
trap undo ERR INT TERM
put signers etc/rosplus/signers 600
put rsp-system usr/local/lib/rosplus/system 755
put rsp-manage usr/local/lib/rosplus/manage 755
put rsp-admin usr/local/lib/rosplus/admin 755
put sudoers etc/sudoers.d/rosplus-system 440
put rsp-watch@.service "$units/rsp-watch@.service" 644
put rsp-rescue.service "$units/rsp-rescue.service" 644
put rsp-rescue.timer "$units/rsp-rescue.timer" 644
link "multi-user.target.wants/rsp-watch@$owner.service" ../rsp-watch@.service
link timers.target.wants/rsp-rescue.timer ../rsp-rescue.timer
put release etc/rosplus-release 644
put rsp usr/local/bin/rsp 755
put rsp usr/local/bin/rsp-login 755
cmp rsp "$root/usr/local/bin/rsp-login"
cmp rsp-system "$root/usr/local/lib/rosplus/system"
sync -f "$root"
trap - ERR INT TERM
echo "ROSPlus 0.4.2 + admin 0.4.1 installed. Unmount before removing the card."
