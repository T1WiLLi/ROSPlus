#!/bin/sh
# Apply to a mounted root tree or to the live system.
set -eu
r=${1:-}
test -f "$r/etc/pam.d/sshd"
test -f "$r/etc/pam.d/common-session-noninteractive"
mkdir -p "$r/etc/systemd/system" "$r/etc/default"
if [ ! -e "$r/etc/default/locale" ]; then echo LANG=C.UTF-8 > "$r/etc/default/locale"; fi
# The appliance does not need a per-login systemd user manager or a login banner.
sed -i -e 's/^@include common-session$/@include common-session-noninteractive/' \
    -e '/^session.*pam_motd\.so/d' -e '/^session.*pam_mail\.so/d' "$r/etc/pam.d/sshd"
ln -sfn /dev/null "$r/etc/systemd/system/getty@tty1.service"
if [ -z "$r" ]; then
    systemctl daemon-reload
    systemctl stop getty@tty1.service
fi
