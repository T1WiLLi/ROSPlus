#!/bin/bash
# Emulate the ARM64 kernel and userspace with a synthetic Wi-Fi config.
# Never read user credentials or modify the flash image.
set -euo pipefail
work=$(mktemp -d "$PWD/test.XXXXXX")
cp -a rootfs "$work/root"
ssh-keygen -q -t ed25519 -N '' -f "$work/root/testkey"
cd "$work/root"
sed -e 's/NOM_DU_WIFI/IEEE/' -e 's/MOT_DE_PASSE_WIFI/password/' \
    -e "s|ssh-ed25519 REMPLACER_PAR_LA_CLE_PUBLIQUE|$(cat testkey.pub)|" ../../rsos.example.toml >boot/firmware/rsos.toml
# The emulator uses an initramfs in place of the physical SD card.
truncate -s 0 etc/fstab
touch var/lib/rsos/grown
ln -s /lib/systemd/systemd init
mkdir -p etc/systemd/system/multi-user.target.wants
cat >etc/systemd/system/smoke.service <<'EOF'
[Unit]
After=ssh.service rsos-setup.service systemd-networkd.service systemd-resolved.service
[Service]
Type=oneshot
StandardOutput=journal+console
StandardError=journal+console
ExecStart=/bin/bash /smoke
EOF
ln -s ../smoke.service etc/systemd/system/multi-user.target.wants/smoke.service
cat >smoke <<'EOF'
set -ex
trap 'journalctl -b -u rsos-setup -u ssh -u systemd-networkd -u systemd-resolved --no-pager | tail -60; systemctl poweroff --force' EXIT
systemctl is-active ssh
systemctl is-active systemd-networkd
systemctl is-active systemd-resolved
grep -q f42c6fc52df0ebef /etc/wpa_supplicant/rsos.conf
ip link set lo up
client=(ssh -4 -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new -i /testkey adminpi@127.0.0.1)
"${client[@]}" 'rsp status --json' | grep -q '"ram_available"'
if "${client[@]}" 'bash'; then exit 1; fi
"${client[@]}" 'rsp logs'
touch /var/lib/rsos/done
rm /boot/firmware/rsos.toml
/usr/local/sbin/rsos-firstboot
echo RSOS_BOOT_OK >/dev/console
EOF
find . -path './usr/share/doc' -prune -o -path './var/cache/apt' -prune -o -path './var/lib/apt/lists' -prune -o -print0 | cpio --null -o -H newc >../test.cpio
cd ../..
timeout 130 qemu-system-aarch64 -M virt -cpu cortex-a72 -m 1024 -smp 4 -nographic -no-reboot \
  -kernel boot/kernel8.img -initrd "$work/test.cpio" \
  -append 'console=ttyAMA0 rootfstype=ramfs rdinit=/init systemd.show_status=yes random.trust_cpu=on' >smoke.log 2>&1 || true
grep -q '^RSOS_BOOT_OK' smoke.log || { tail -60 smoke.log; exit 1; }
echo "ARM64 init, network services and key-only SSH passed"
