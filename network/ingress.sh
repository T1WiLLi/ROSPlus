#!/bin/bash
# Called with the network lock held. Stop the previous listener before changing ACLs.
set -euo pipefail
umask 077
cd /var/lib/rosplus-apps
state=/var/lib/rosplus-network
base=/etc/rosplus/config
source "$base/security.sh"
cfg=/etc/rosplus/ingress
unit=/etc/systemd/system/rsp-ingress.service
install -d -m700 "$state"
if [[ -e $unit ]]; then systemctl disable --now rsp-ingress; fi
install -m600 app-peers "$state/app-peers.new"
mv "$state"/app-peers{.new,}
install -m600 app-hosts "$state/app-hosts.new"
mv "$state"/app-hosts{.new,}
if [[ -e $state/enabled ]]; then
    shopt -s nullglob
    source /etc/rosplus/config/vpn.sh
    dns_reload
fi
if [[ ! -s lan-hosts ]]; then lan_firewall ""; fi
if [[ ! -s app-hosts && ! -s lan-hosts && $1 != tunnel ]]; then exit 0; fi
if ! id rsp-ingress >/dev/null 2>&1; then
    useradd -r -U -M -s /usr/sbin/nologin rsp-ingress
    touch proxy-user
fi
test -f proxy-user
install -d -m750 -g rsp-ingress "$cfg"
install -m640 -g rsp-ingress routes.yml "$cfg/routes.yml"
args=()
if [[ -s app-hosts ]]; then
    test -e "$state/enabled"
    wg show rsp0 >/dev/null
    nft list table inet rsp_vpn >/dev/null
    args+=(--entrypoints.vpn.address=10.77.0.1:443)
fi
if [[ -s lan-hosts ]]; then
    read -r lan_ip lan_name <lan-hosts
    ip -4 -o addr show scope global | awk -v ip="$lan_ip" '$2 ~ /^(eth|en|wl)/ && $4 == ip "/24" {found=1} END{exit !found}'
    args+=("--entrypoints.lan.address=$lan_ip:443")
fi
if [[ -s app-hosts || -s lan-hosts ]]; then
    if [[ ! -s ca.key ]]; then
        openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 \
            -subj '/CN=ROSPlus private apps' -addext basicConstraints=critical,CA:TRUE \
            -keyout ca.key -out ca.crt
    fi
    { cat app-hosts; if [[ -s lan-hosts ]]; then cat lan-hosts; fi; } | awk '{print "DNS:" $2}' | paste -sd, >names
    echo "subjectAltName=$(cat names)" >extensions
    echo "extendedKeyUsage=serverAuth" >>extensions
    openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj '/CN=ROSPlus' -keyout vpn.key -out vpn.csr
    openssl x509 -req -in vpn.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 365 -extfile extensions -out vpn.crt
    install -m640 -g rsp-ingress vpn.key vpn.crt "$cfg/"
fi
if [[ $1 == tunnel ]]; then args+=(--entrypoints.tunnel.address=127.0.0.1:9080); fi
cat >"$unit" <<EOF
[Unit]
Description=ROSPlus application ingress
After=docker.service rsp-vpn.service
[Service]
User=rsp-ingress
Environment=HOME=$cfg XDG_CONFIG_HOME=$cfg
ExecStart=/usr/local/bin/rsp-traefik --global.checknewversion=false --global.sendanonymoususage=false --providers.file.filename=$cfg/routes.yml --providers.file.watch=false ${args[*]}
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
Restart=on-failure
RestartSec=5
[Install]
WantedBy=multi-user.target
EOF
chmod 644 "$unit"
systemctl daemon-reload
systemctl enable --now rsp-ingress
for attempt in {1..20}; do
    sleep 0.5
    systemctl is-active -q rsp-ingress || continue
    if [[ -s lan-hosts ]]; then
        curl -s --cacert ca.crt --max-time 2 --resolve "$lan_name:443:$lan_ip" "https://$lan_name/" -o /dev/null || continue
    fi
    if [[ -s app-hosts ]]; then
        host=$(awk 'NR==1 {print $2}' app-hosts)
        curl -s --cacert ca.crt --max-time 2 --resolve "$host:443:10.77.0.1" "https://$host/" -o /dev/null || continue
    fi
    if [[ $1 == tunnel ]]; then curl -s --max-time 2 http://127.0.0.1:9080/ -o /dev/null || continue; fi
    if [[ -s lan-hosts ]]; then lan_firewall lan-hosts; fi
    exit 0
done
echo 'Traefik failed to start. Check rsp-ingress.service.' >&2
exit 1
