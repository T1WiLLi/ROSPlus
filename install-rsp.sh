#!/bin/sh
# Source files are staged in the current directory. Optional argument: image root.
set -eu
r=${1:-}
install -d -m755 "$r/usr/local/bin" "$r/usr/local/lib/rosplus" "$r/etc/systemd/system"
install -m755 rsp "$r/usr/local/bin/rsp"
install -m755 rsp "$r/usr/local/bin/rsp-login"
install -m755 rsp-admin "$r/usr/local/lib/rosplus/admin"
install -m755 rsp-manage "$r/usr/local/lib/rosplus/manage"
install -d -m755 "$r/etc/rosplus/config"
install -m644 network/*.sh "$r/etc/rosplus/config/"
install -m755 rsp-system "$r/usr/local/lib/rosplus/system"
install -d -m755 "$r/etc/rosplus" "$r/etc/systemd/system/timers.target.wants"
install -m644 rsp-rescue.timer rsp-rescue.service "$r/etc/systemd/system/"
ln -sfn ../rsp-rescue.timer "$r/etc/systemd/system/timers.target.wants/rsp-rescue.timer"
install -m644 rsp-watch@.service "$r/etc/systemd/system/rsp-watch@.service"
install -m755 grow-root.sh "$r/usr/local/lib/rosplus/grow-root"
install -m755 rosplus-firstboot "$r/usr/local/sbin/rsos-firstboot"
echo 'ROSPlus 0.6.4' >"$r/etc/rosplus-release"
cat >"$r/etc/systemd/system/rosplus-grow.service" <<'EOF'
[Unit]
Description=ROSPlus microSD expansion
After=local-fs.target
ConditionPathExists=!/var/lib/rsos/grown
Before=rsos-setup.service
[Service]
Type=oneshot
TimeoutStartSec=180
ExecStart=/usr/local/lib/rosplus/grow-root
ExecStartPost=/usr/bin/touch /var/lib/rsos/grown
[Install]
WantedBy=multi-user.target
EOF
mkdir -p "$r/etc/systemd/system/multi-user.target.wants"
ln -sfn ../rosplus-grow.service "$r/etc/systemd/system/multi-user.target.wants/rosplus-grow.service"
sh profile.sh "$r"
