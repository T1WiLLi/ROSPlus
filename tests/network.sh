#!/bin/bash
# Only inside the disposable ARM64 guest with synthetic credentials.
set -euo pipefail
test -e /testkey && test -f /smoke && test -e /etc/systemd/system/smoke.service
net() { /usr/local/lib/rosplus/manage "net-$1" system <<<"${2:-}"; }
deny() { if "$@"; then echo "Unexpected success $1"; exit 1; fi; }
net vpn-on pi.example.test
deny net private
net guard-on
net guard-off
net dns-add demo.example.test
systemctl is-active --quiet rsp-dns
deny net dns-add ../bad
wg genkey >/client-key
pub=$(wg pubkey </client-key)
net peer-add "guest $pub" | grep '10.77.0.2/32'
deny net admin-add "duplicate $pub"
ip netns add client
ip link add client0 type wireguard
ip link set client0 netns client
ns() { ip netns exec client "$@"; }
ns ip link set lo up
ns wg set client0 private-key /client-key peer "$(wg show rsp0 public-key)" endpoint 127.0.0.1:51820 allowed-ips 10.77.0.1/32
ns ip addr add 10.77.0.2/24 dev client0
ns ip link set client0 up
ns bash -ec '
    exec 3<>/dev/udp/10.77.0.1/53
    printf "\x11\x22\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x04demo\x07example\x04test\x00\x00\x01\x00\x01" >&3
    timeout 8 dd bs=512 count=1 <&3 2>/dev/null | tail -c 4 | od -An -tu1 | grep -E "10 +77 +0 +1"
'
login=(ssh -o BatchMode=yes -o ConnectTimeout=5 -o StrictHostKeyChecking=accept-new -i /testkey adminpi@10.77.0.1)
deny ns "${login[@]}" 'rsp status'
net peer-remove guest
net admin-add "owner $pub"
ns "${login[@]}" 'rsp status --json' | grep ram_available
deny net private
ns "${login[@]}" 'rsp security private --confirm'
deny net vpn-off
deny net peer-remove owner
deny net confirm
ns "${login[@]}" 'rsp security confirm'
deny net peer-remove owner
net lan
net dns-remove demo.example.test
net peer-remove owner
net vpn-off
net firewall-on
deny net confirm
net cancel
echo RSP_NETWORK_OK
