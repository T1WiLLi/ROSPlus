#!/bin/bash
# Emulate the ARM64 kernel and userspace with a synthetic Wi-Fi config.
# Never read user credentials or modify the flash image.
set -euo pipefail
work=$(mktemp -d "$PWD/test.XXXXXX")
cp -a rootfs "$work/root"
cp tests/network.sh "$work/root/network-test"
ssh-keygen -q -t ed25519 -N '' -f "$work/root/testkey"
cd "$work/root"
sed -e 's/YOUR_WIFI_NAME/IEEE/' -e 's/YOUR_WIFI_PASSWORD/password/' \
    -e "s|ssh-ed25519 REPLACE_WITH_PUBLIC_KEY|$(cat testkey.pub)|" ../../rsos.example.toml >boot/firmware/rsos.toml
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
trap 'journalctl -b -u rsos-setup -u ssh -u systemd-networkd -u systemd-resolved -u rsp-dns -u rsp-ssh-scan --no-pager | tail -60; systemctl poweroff --force' EXIT
systemctl is-active ssh
systemctl is-active systemd-networkd
systemctl is-active systemd-resolved
grep -q f42c6fc52df0ebef /etc/wpa_supplicant/rsos.conf
ip link set lo up
client=(ssh -4 -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new -i /testkey adminpi@127.0.0.1)
"${client[@]}" 'rsp status --json' | grep -q '"ram_available"'
if "${client[@]}" 'bash'; then exit 1; fi
"${client[@]}" 'rsp logs'
bash -ex /network-test
manage=/usr/local/lib/rosplus/manage
sudo -u adminpi /usr/local/bin/rsp app status | grep -q 'rsp app setup'
sudo -u adminpi /usr/local/bin/rsp app init demo/test/site test:1 8080
sudo -u adminpi /usr/local/bin/rsp app plan demo/test/site | grep -q Vpn
deny() { if "$@"; then echo 'Unexpected permission'; exit 1; fi; }
deny "$manage" delete root
deny "$manage" delete adminpi
deny "$manage" member-create rsp-fake
"$manage" member-create alice
deny sudo -u alice /usr/local/bin/rsp app status
deny "$manage" password-only alice
deny "$manage" password alice <<< short
"$manage" key alice </testkey.pub
"$manage" key-only alice
member=(ssh -4 -o BatchMode=yes -i /testkey alice@127.0.0.1)
"${member[@]}" 'rsp status --json' | grep -q '"ram_available"'
"$manage" observer alice
sudo -l -U alice /usr/local/lib/rosplus/admin doctor
deny sudo -l -U alice /usr/local/lib/rosplus/admin reboot
"$manage" member alice
deny sudo -l -U alice /usr/local/lib/rosplus/admin doctor
printf '#!/bin/sh\necho synthetic-password-47\n' >/ask
chmod 700 /ask
export SSH_ASKPASS=/ask SSH_ASKPASS_REQUIRE=force DISPLAY=:0
password=(ssh -4 -o NumberOfPasswordPrompts=1 -o PreferredAuthentications=password alice@127.0.0.1)
"$manage" password alice <<< synthetic-password-47
deny "${password[@]}" 'rsp status --json'
"$manage" password-only alice
deny "${member[@]}" 'rsp status --json'
"${password[@]}" 'rsp status --json' | grep -q '"ram_available"'
"$manage" either alice
"${password[@]}" 'rsp status --json' | grep -q '"ram_available"'
"${member[@]}" 'rsp status --json' | grep -q '"ram_available"'
"$manage" create sensor
deny "$manage" observer rsp-sensor
deny "$manage" password rsp-sensor <<< synthetic-password-47
"$manage" key rsp-sensor </testkey.pub
agent=(ssh -4 -o BatchMode=yes -i /testkey rsp-sensor@127.0.0.1)
"${agent[@]}" 'bash' | grep -q '"ram_available"'
"${client[@]}" 'rsp status --json' | grep -q '"ram_available"'
"$manage" revoke alice
deny "${member[@]}" 'rsp status --json'
deny "${password[@]}" 'rsp status --json'
"$manage" revoke rsp-sensor
deny "${agent[@]}" 'rsp status --json'
sleep 3
"$manage" delete rsp-sensor
"$manage" delete alice
test -d /home/.rosplus-archive/alice-1001
deny id alice
deny id rsp-sensor
"${client[@]}" 'rsp status --json' | grep -q '"ram_available"'
touch /var/lib/rsos/done
rm /boot/firmware/rsos.toml
/usr/local/sbin/rsos-firstboot
echo RSOS_BOOT_OK >/dev/console
EOF
find . -path './usr/share/doc' -prune -o -path './var/cache/apt' -prune -o -path './var/lib/apt/lists' -prune -o -print0 | cpio --null -o -H newc >../test.cpio
cd ../..
timeout 1200 qemu-system-aarch64 -M virt -cpu cortex-a72 -m 1024 -smp 1 -nographic -no-reboot \
  -kernel boot/kernel8.img -initrd "$work/test.cpio" \
  -append 'console=ttyAMA0 rootfstype=ramfs rdinit=/init systemd.show_status=yes random.trust_cpu=on' >smoke.log 2>&1 || true
grep -q '^RSOS_BOOT_OK' smoke.log || { tail -60 smoke.log; exit 1; }
echo "ARM64 init, network services and key-only SSH passed"
