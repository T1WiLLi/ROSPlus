# Sourced only by network.sh.
valid_name() { [[ $1 =~ ^[a-z][a-z0-9_-]{0,30}$ ]] || fail 'Invalid client name.'; }
protect_admin() { [[ ! -e $state/private && ! -e $state/trial ]] || fail 'Restore LAN administration first.'; }
guard() {
    # A separate table runs before host firewall rules. Never forward peer traffic.
    {
        echo 'add table inet rsp_vpn'
        echo 'delete table inet rsp_vpn'
        echo 'table inet rsp_vpn {'
        echo 'chain input { type filter hook input priority -100; policy accept;'
        echo 'iifname != "rsp0" iifname != "lo" ip daddr 10.77.0.1 drop'
        echo 'iifname != "rsp0" ip saddr 10.77.0.0/24 iifname != "lo" drop'
        for f in "$state"/peers/*; do
            read -r ip role key <"$f"
            if [[ $role == admin ]]; then
                echo "iifname \"rsp0\" ip saddr $ip ip daddr 10.77.0.1 tcp dport 22 accept"
            fi
        done
        echo 'iifname "rsp0" ip daddr 10.77.0.1 tcp dport { 53, 443 } accept'
        echo 'iifname "rsp0" ip daddr 10.77.0.1 udp dport 53 accept'
        echo 'iifname "rsp0" drop'
        echo '}'
        echo 'chain forward { type filter hook forward priority -100; policy accept; iifname "rsp0" drop; }'
        echo '}'
    } | nft -f -
}
dns_reload() {
    local f
    install -d -m755 /run/rsp-dns
    for f in "$state"/names/*; do echo "10.77.0.1 ${f##*/}"; done >/run/rsp-dns/new
    if [[ -s $state/app-hosts ]]; then cat "$state/app-hosts" >>/run/rsp-dns/new; fi
    chmod 644 /run/rsp-dns/new
    mv /run/rsp-dns/{new,hosts}
    if systemctl is-active --quiet rsp-dns; then
        systemctl kill -s HUP --kill-whom=main rsp-dns
    else
        systemctl start rsp-dns
    fi
}
units() {
    cat >/etc/systemd/system/rsp-vpn.service <<'EOF'
[Unit]
Description=ROSPlus private application network
After=local-fs.target ufw.service
Before=ssh.service
ConditionPathExists=/var/lib/rosplus-network/enabled
[Service]
Type=oneshot
ExecStart=/bin/bash /etc/rosplus/config/network.sh boot
RemainAfterExit=yes
[Install]
WantedBy=multi-user.target
EOF
    cat >/etc/systemd/system/rsp-dns.service <<'EOF'
[Unit]
Description=ROSPlus VPN-only DNS
[Service]
ExecStart=/usr/sbin/dnsmasq --keep-in-foreground --pid-file= --log-facility=- --conf-file=/dev/null --interface=rsp0 --except-interface=lo --bind-interfaces --no-resolv --no-hosts --addn-hosts=/run/rsp-dns/hosts --local=/#/ --user=nobody --group=nogroup
Restart=on-failure
RestartSec=5
ProtectHome=yes
ProtectSystem=strict
EOF
    systemctl daemon-reload
    systemctl enable rsp-vpn.service
}
up() {
    guard
    if ! ip link show rsp0 >/dev/null 2>&1; then
        ip link add rsp0 type wireguard
    fi
    ip address replace 10.77.0.1/24 dev rsp0
    wg set rsp0 private-key "$state/private-key" listen-port 51820
    for f in "$state"/peers/*; do
        read -r ip role key <"$f"
        wg set rsp0 peer "$key" allowed-ips "$ip/32"
    done
    ip link set rsp0 mtu 1420 up
    dns_reload
}
profile() {
    read -r ip role key <"$state/peers/$1"
    echo '[Interface]'
    echo "Address = $ip/32"
    echo 'PrivateKey = <client private key>'
    echo 'DNS = 10.77.0.1'
    echo '[Peer]'
    echo "PublicKey = $(wg pubkey <"$state/private-key")"
    echo "Endpoint = $(cat "$state/endpoint"):51820"
    echo 'AllowedIPs = 10.77.0.1/32'
    echo 'PersistentKeepalive = 25'
}
peer_add() {
    read -r name key more <<<"$input"
    valid_name "$name"
    [[ ! -e $state/peers/$name && -z $more && $key =~ ^[A-Za-z0-9+/]{43}=$ ]] || fail 'Expected a new name and WireGuard public key.'
    [[ $(printf '%s' "$key" | base64 -d | base64) == "$key" && $key != AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA= ]] || fail 'Invalid public key.'
    [[ $key != "$(wg pubkey <"$state/private-key")" ]] || fail 'Server key.'
    declare -A used=()
    # A revoked address must never transfer a live allow-list to another peer.
    if [[ -s $state/app-peers ]]; then
        while read -r reserved ip; do
            [[ $name != "$reserved" ]] || fail 'Name still used by an app policy.'
            used[$ip]=1
        done <"$state/app-peers"
    fi
    for f in "$state"/peers/*; do
        read -r ip role other <"$f"
        [[ $key != "$other" ]] || fail 'Duplicate key.'
        used[$ip]=1
    done
    for ((i=2;i<=254;i++)); do
        ip=10.77.0.$i
        [[ -z ${used[$ip]:-} ]] && break
    done
    (( i <= 254 )) || fail 'No addresses left.'
    role=app
    if [[ $verb == admin-add ]]; then role=admin; fi
    printf '%s %s %s\n' "$ip" "$role" "$key" >"$state/new"
    mv "$state/new" "$state/peers/$name"
    if ! wg set rsp0 peer "$key" allowed-ips "$ip/32"; then rm "$state/peers/$name"; fail 'WireGuard rejected key.'; fi
    guard
    audit "$verb" "$name"
    profile "$name"
}
vpn() {
    case "$1" in
        boot)
            if [[ -f $state/private ]]; then restrict_ssh; fi
            up
            return;;
        vpn-on)
            read_input
            [[ $input =~ ^[A-Za-z0-9][A-Za-z0-9.-]{0,251}$ ]] || fail 'Enter a server IP or DNS name.'
            if [[ ! -e $state/enabled ]]; then
                ! ip -4 route show | grep -q '^10\.77\.0\.0/24 ' || fail 'VPN subnet already in use.'
                ! ip link show rsp0 >/dev/null 2>&1 || fail 'Interface already exists.'
            fi
            if [[ ! -s $state/private-key ]]; then wg genkey >"$state/private-key"; fi
            echo "$input" >"$state/endpoint"
            units
            touch "$state/enabled"
            up;;
        vpn-off)
            protect_admin
            [[ ! -s $state/app-hosts ]] || fail 'Stop VPN apps before disabling WireGuard.'
            test -e "$state/enabled"
            systemctl stop rsp-dns
            if ip link show rsp0 >/dev/null 2>&1; then ip link del rsp0; fi
            rm "$state/enabled"
            systemctl disable --now rsp-vpn
            nft delete table inet rsp_vpn;;
        *)
            [[ -e $state/enabled ]] || fail 'Enable WireGuard first.'
            read_input
            case "$1" in
                peer-add|admin-add) peer_add; return;;
                dns-add|dns-remove)
                    [[ $input =~ ^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$ && ${#input} -le 253 ]] || fail 'Invalid DNS name.'
                    awk -F. '{for(i=1;i<=NF;i++) if(length($i)>63)exit 1}' <<<"$input"
                    if [[ $1 == dns-add ]]; then touch "$state/names/$input"; else rm "$state/names/$input"; fi
                    dns_reload;;
                profile) valid_name "$input"; profile "$input"; return;;
                peer-remove)
                    valid_name "$input"
                    read -r ip role key <"$state/peers/$input"
                    if [[ $role == admin ]]; then protect_admin; fi
                    wg set rsp0 peer "$key" remove
                    rm "$state/peers/$input"
                    guard;;
            esac;;
    esac
    audit "$1" "${input:-}"
}
