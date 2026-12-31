#!/bin/bash
# Run as root in a private mount namespace (unshare -m).
set -euo pipefail
if [ ! -d rootfs ]; then
  debootstrap --foreign --arch=arm64 --variant=minbase --include=openssh-server,wpasupplicant,iw,firmware-brcm80211,wireless-regdb,sudo,ca-certificates,kmod,iproute2,systemd-sysv --components=main,non-free-firmware bookworm rootfs https://deb.debian.org/debian
fi
export DEBIAN_FRONTEND=noninteractive
unset WSL_INTEROP WSLENV
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
if [ -d rootfs/debootstrap ]; then
  chroot rootfs /debootstrap/debootstrap --second-stage
fi
mount --bind /dev rootfs/dev
mount -t proc proc rootfs/proc
cp --remove-destination /etc/resolv.conf rootfs/etc/resolv.conf
printf '#!/bin/sh\nexit 101\n' >rootfs/usr/sbin/policy-rc.d
chmod +x rootfs/usr/sbin/policy-rc.d
cat >rootfs/etc/apt/sources.list <<'EOF'
deb https://deb.debian.org/debian bookworm main non-free-firmware
deb https://deb.debian.org/debian-security bookworm-security main non-free-firmware
EOF
chroot rootfs apt-get update -o APT::Update::Error-Mode=any
chroot rootfs apt-get -y --no-install-recommends upgrade
chroot rootfs apt-get -y --no-install-recommends install nano fdisk udev dbus libnss-systemd libpam-systemd dosfstools systemd-resolved systemd-timesyncd firmware-brcm80211
chroot rootfs apt-get -y --no-install-recommends install ufw wireguard-tools dnsmasq-base nftables
chroot rootfs apt-get clean
rm -f rootfs/usr/sbin/policy-rc.d rootfs/etc/ssh/ssh_host_* rootfs/var/lib/dbus/machine-id rootfs/etc/dpkg/dpkg.cfg.d/99rsos-build
truncate -s 0 rootfs/etc/machine-id
ln -sf /run/systemd/resolve/stub-resolv.conf rootfs/etc/resolv.conf
