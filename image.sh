#!/bin/bash
# Run as root inside the build directory. No block devices are opened.
set -euo pipefail
r="$PWD/rootfs"
test -x "$r/usr/sbin/sshd"
test -x "$r/lib/systemd/systemd-resolved"
test -x "$r/lib/systemd/systemd-udevd"
test -s "$r/lib/firmware/brcm/brcmfmac43455-sdio.raspberrypi,4-model-b.txt"
test ! -e "$r/usr/sbin/policy-rc.d"
test -z "$(find "$r/etc/ssh" -name 'ssh_host_*')"
# The downstream Pi kernel trusts the upstream signing keys for wireless-regdb.
chroot "$r" update-alternatives --set regulatory.db /lib/firmware/regulatory.db-upstream
mkdir -p boot
for f in start4.elf fixup4.dat LICENCE.broadcom; do
  test -s "boot/$f" || curl -fsSL --retry 3 "https://raw.githubusercontent.com/raspberrypi/firmware/12eeaa12865869b07db760f4bbb7507ec6f1976c/boot/$f" -o "boot/$f"
done
cp linux/arch/arm64/boot/Image boot/kernel8.img
cp linux/arch/arm64/boot/dts/broadcom/bcm2711-rpi-4-b.dtb boot/
cp rsos.example.toml boot/
cat >boot/config.txt <<'EOF'
[all]
arm_64bit=1
kernel=kernel8.img
gpu_mem=32
disable_splash=1
dtparam=audio=off
EOF
echo 'root=PARTUUID=52534f53-02 rootfstype=ext4 rootwait rw console=tty1 net.ifnames=0 cma=8M quiet cgroup_enable=memory' >boot/cmdline.txt
cat >"$r/etc/fstab" <<'EOF'
PARTUUID=52534f53-02 / ext4 defaults,noatime 0 1
PARTUUID=52534f53-01 /boot/firmware vfat defaults,umask=0077 0 2
EOF
mkdir -p "$r"/{boot/firmware,var/lib/rsos,etc/systemd/network,etc/systemd/resolved.conf.d,etc/systemd/journald.conf.d,etc/ssh/sshd_config.d,etc/wpa_supplicant,usr/local/sbin}
cp -a modules/lib/modules "$r/lib/"
chown -R root:root "$r/lib/modules"
rm -f "$r"/lib/modules/*/build
echo brcmfmac >"$r/etc/modules-load.d/rsos.conf"
cp target/aarch64-unknown-linux-musl/release/{rosplus-firstboot,rsp,rsp-system} .
sh install-rsp.sh "$r"
echo rustserver >"$r/etc/hostname"
cat >"$r/etc/systemd/network/20-rsos.network" <<'EOF'
[Match]
Name=wlan0
[Network]
DHCP=ipv4
MulticastDNS=yes
LinkLocalAddressing=no
IPv6AcceptRA=no
[DHCPv4]
UseHostname=no
EOF
printf '[Resolve]\nMulticastDNS=yes\nLLMNR=no\n' >"$r/etc/systemd/resolved.conf.d/rsos.conf"
printf '[Journal]\nStorage=volatile\nRuntimeMaxUse=2M\n' >"$r/etc/systemd/journald.conf.d/rsos.conf"
units="$r/etc/systemd/system"
cat >"$units/rsos-setup.service" <<'EOF'
[Unit]
Description=ROSPlus first boot
RequiresMountsFor=/boot/firmware
Before=ssh.service rsos-wifi.service
[Service]
Type=oneshot
RemainAfterExit=yes
UMask=0077
ExecStart=/usr/local/sbin/rsos-firstboot
ExecStartPost=/bin/sync
EOF
mkdir -p "$units/ssh.service.d"
cat >"$units/ssh.service.d/rsos.conf" <<'EOF'
[Unit]
Requires=rsos-setup.service
After=rsos-setup.service
EOF
cat >"$units/rsos-wifi.service" <<'EOF'
[Unit]
Requires=rsos-setup.service
After=rsos-setup.service systemd-modules-load.service
StartLimitIntervalSec=0
[Service]
ExecStart=/usr/sbin/wpa_supplicant -Dnl80211 -iwlan0 -c/etc/wpa_supplicant/rsos.conf
Restart=always
RestartSec=5
[Install]
WantedBy=multi-user.target
EOF
cat >"$units/rsos-ready.service" <<'EOF'
[Unit]
After=rsos-wifi.service ssh.service systemd-networkd.service
ConditionPathExists=!/var/lib/rsos/done
[Service]
Type=oneshot
TimeoutStartSec=0
ExecStart=/usr/local/sbin/rsos-ready
[Install]
WantedBy=multi-user.target
EOF
cat >"$r/usr/local/sbin/rsos-ready" <<'EOF'
#!/bin/sh
set -eu
cd /boot/firmware
systemctl is-active --quiet rsos-setup.service || exit 1
until ip -4 -o addr show dev wlan0 scope global 2>/dev/null | grep -q 'inet ' && systemctl is-active --quiet ssh.service; do
    sleep 5
done
ip -4 -o addr show dev wlan0 scope global >rsos-status.txt
sync
touch /var/lib/rsos/done
sync
rm -f rsos.toml
sync
EOF
chmod +x "$r/usr/local/sbin/rsos-ready"
cat >"$r/usr/local/sbin/rsos-memory" <<'EOF'
#!/bin/sh
awk '/^MemTotal:/{t=$2} /^MemAvailable:/{a=$2} END {printf "MemTotal - MemAvailable = %.1f MB (estimate)\n",(t-a)*1024/1000000}' /proc/meminfo
ps -eo rss,comm --sort=-rss | head -15
EOF
chmod +x "$r/usr/local/sbin/rsos-memory"
systemctl --root="$r" enable ssh systemd-networkd systemd-resolved rsos-wifi rsos-ready
systemctl --root="$r" mask wpa_supplicant.service systemd-networkd-wait-online.service
test -x "$r/usr/sbin/wpa_supplicant"
test -x "$r/usr/bin/hostname"
test -x "$r/usr/bin/ps"
test -s "$r/lib/firmware/brcm/brcmfmac43455-sdio.bin"
truncate -s 0 fat.img root.img ROSPlus.img
truncate -s 128M fat.img
mkfs.vfat -F32 -n RSOSBOOT fat.img
mcopy -i fat.img boot/* ::
truncate -s 1536M root.img
mkfs.ext4 -q -F -L RSOSROOT -d "$r" root.img
e2fsck -fn root.img
fsck.vfat -n fat.img
truncate -s 1668M ROSPlus.img
sfdisk ROSPlus.img <<'EOF'
label: dos
label-id: 0x52534f53
start=8192, size=262144, type=c, bootable
start=270336, size=3145728, type=83
EOF
dd if=fat.img of=ROSPlus.img bs=1M seek=4 conv=notrunc,sparse status=none
dd if=root.img of=ROSPlus.img bs=1M seek=132 conv=notrunc,sparse status=none
sfdisk --verify ROSPlus.img
sha256sum ROSPlus.img > ROSPlus.img.sha256
