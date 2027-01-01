# Privileged policy changes. Only the server owner may call these through sudo.
security_status() {
    if [[ -e $state/trial ]]; then echo "Trial   $(cut -d' ' -f1 "$state/trial")   5 min"; fi
    if [[ -e $state/private ]]; then echo 'SSH   VPN only'; else echo 'SSH   LAN'; fi
    if [[ -e $state/monitor ]]; then
        echo 'SSH guard   ON'
        nft list set inet rsp_auth blocked
    else echo 'SSH guard   OFF'; fi
    ufw status numbered
    if [[ -f $state/ufw ]]; then echo 'UFW   managed'; fi
}
ticks() { awk '{printf "%d\n",$1*100}' /proc/uptime; }
# Verify an actual sshd ancestor and its kernel-reported TCP socket. Environment
# variables supplied by a shell are insufficient evidence of a VPN login.
prove() {
    local pid=$PPID name parent start socket src f ip role key now line
    now=$(ticks)
    while (( pid > 1 )); do
        name=$(cat "/proc/$pid/comm")
        read -r parent start < <(sed 's/^.*) //' "/proc/$pid/stat" | awk '{print $2,$20}')
        if [[ $name == sshd && $(readlink "/proc/$pid/exe") == /usr/sbin/sshd ]]; then
            socket=$(ss -Htnp state established '( sport = :22 )' | awk -v p="pid=$pid," 'index($0,p){print $3,$4}')
            if [[ -n $socket ]]; then
                (( now-start < 30000 && start > $1 )) || fail 'Open a new SSH connection.'
                if [[ $2 == firewall ]]; then return 0; fi
                [[ $socket == '10.77.0.1:22 10.77.0.'* ]] || fail 'Connect through the administrator VPN.'
                src=${socket#* }
                src=${src%:*}
                for f in "$state"/peers/*; do
                    read -r ip role key <"$f"
                    [[ $role == admin && $ip == "$src" ]] || continue
                    line=$(wg show rsp0 allowed-ips | awk -v k="$key" '$1==k{print $2}')
                    [[ $line == "$ip/32" ]] && return 0
                done
                fail 'Active administrator profile required.'
            fi
        fi
        pid=$parent
    done
    fail 'A fresh SSH login is required.'
}
restrict_ssh() {
    nft -f - <<'EOF'
add table inet rsp_private
delete table inet rsp_private
table inet rsp_private {
 chain input {
  type filter hook input priority -110; policy accept;
  iifname != "rsp0" iifname != "lo" tcp dport 22 ct state new drop
 }
}
EOF
}
remove_table() {
    if nft list table inet "$1" >/dev/null 2>&1; then nft delete table inet "$1"; fi
}
expire() {
    [[ -f $state/trial ]] || return 0
    read -r type started <"$state/trial"
    if [[ $type == private ]]; then remove_table rsp_private; rm -f "$state/private"
    else
        lan_firewall "" || echo 'Check ROSPlus-LAN rules' >&2
        ufw --force disable
        rm -f "$state/ufw"
    fi
    rm "$state/trial"
    audit rollback "$type"
}
arm() {
    [[ ! -e $state/trial ]] || fail 'Trial already pending.'
    # The persistent unit also handles an unexpected reboot before confirmation.
    cat >/etc/systemd/system/rsp-access-recover.service <<'EOF'
[Unit]
Description=ROSPlus pending access rollback
After=ufw.service local-fs.target
Before=ssh.service rsp-vpn.service
ConditionPathExists=/var/lib/rosplus-network/trial
[Service]
Type=oneshot
ExecStart=/bin/bash /etc/rosplus/config/network.sh expire
[Install]
WantedBy=multi-user.target
EOF
    systemctl daemon-reload
    systemctl enable rsp-access-recover.service
    systemctl stop rsp-access-deadline.timer 2>/dev/null || true
    systemd-run --quiet --collect --unit=rsp-access-deadline --on-active=300s --timer-property=AccuracySec=1s /bin/bash "$base/network.sh" expire
    echo "$1 $(ticks)" >"$state/trial"
    sync -f "$state"
}
# The network lock serializes firewall changes with all Traefik revisions.
# Only the LAN entry point needs a dynamic rule. Tunnel uses loopback,
# internal apps have no listener and the VPN has its own interface policy.
lan_firewall() {
    [[ -f $state/ufw ]] || return 0
    local hosts=$1 addr='' dev='' subnet='' rules line wanted='' found=no
    if [[ -s $hosts ]]; then
        read -r addr _ <"$hosts"
        [[ $addr =~ ^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.) ]] || return 1
        dev=$(ip -4 -o addr show scope global | awk -v ip="$addr" '$2 ~ /^(eth|en|wl)/ && $4 == ip "/24" {print $2}')
        [[ $dev =~ ^[[:alnum:]_.-]+$ ]] || return 1
        subnet=${addr%.*}.0/24
        wanted="$addr 443/tcp on $dev ALLOW $subnet"
    fi
    rules=$(LC_ALL=C ufw status | awk '{$1=$1; print}') || return 1
    [[ $rules == "Status: active"* ]] || return 0
    while IFS= read -r line; do
        line=${line/ ALLOW IN / ALLOW }
        if [[ -n $wanted && ( $line == "$wanted" || $line == "$wanted #"* ) ]]; then
            # An identical manual rule already grants access. Never claim it.
            found=yes
        elif [[ $line =~ ^([0-9.]+)\ 443/tcp\ on\ ([a-zA-Z0-9_.-]+)\ ALLOW\ ([0-9.]+/24)\ #\ ROSPlus-LAN$ ]]; then
            ufw --force delete allow in on "${BASH_REMATCH[2]}" proto tcp from "${BASH_REMATCH[3]}" to "${BASH_REMATCH[1]}" port 443 || return 1
        fi
    done <<<"$rules"
    if [[ -n $wanted && $found == no ]]; then
        ufw allow in on "$dev" proto tcp from "$subnet" to "$addr" port 443 comment ROSPlus-LAN
    fi
}
firewall() {
    [[ ! -e $state/ufw ]] || fail 'Already managed.'
    ufw status | grep -q '^Status: inactive' || fail 'Existing firewall is not managed by ROSPlus.'
    arm firewall
    trap 'expire' ERR
    ufw allow 22/tcp
    ufw allow 51820/udp
    ufw allow in on rsp0 to 10.77.0.1 port 53
    ufw allow in on rsp0 to 10.77.0.1 port 443 proto tcp
    ufw --force enable
    touch "$state/ufw"
    lan_firewall /var/lib/rosplus-apps/lan-hosts
    trap - ERR
}
web_rule() {
    [[ -f $state/ufw && ! -e $state/trial ]] || fail 'Confirm the firewall first.'
    local rules
    rules=$(ufw status)
    [[ $rules == 'Status: active'* ]] || fail 'Firewall inactive.'
    local -a rule=(allow proto tcp from any to any port 80,443)
    if [[ $1 == web-on ]]; then
        if grep -Eq '^(80,443|443,80)/tcp([[:space:]]|$)' <<<"$rules"; then
            fail 'Existing combined web rule. Review UFW first.'
        fi
        ufw "${rule[@]}" comment ROSPlus-Web
    else
        # Never delete single-port rules, the rsp0 rule or a foreign combined rule.
        if ! grep -Eq '^80,443/tcp([[:space:]]+\(v6\))?[[:space:]]+ALLOW[[:space:]]+Anywhere([[:space:]]+\(v6\))?[[:space:]]+# ROSPlus-Web$' <<<"$rules"; then
            [[ $1 == firewall-off ]] && return 0
            fail 'Managed web rule not found.'
        fi
        if grep -E '^80,443/tcp[[:space:]]' <<<"$rules" | grep -v ' # ROSPlus-Web$' >/dev/null; then
            fail 'Conflicting web rules. Review UFW first.'
        fi
        ufw --force delete "${rule[@]}"
    fi
}
port() {
    [[ -e $state/ufw && ! -e $state/trial ]] || fail 'Confirm the firewall first.'
    read_input
    [[ $input =~ ^([1-9][0-9]{0,4})/(tcp|udp)$ ]] || fail 'Expected port/tcp or port/udp.'
    local n=${BASH_REMATCH[1]}
    ((n<=65535 && n!=22 && n!=53 && n!=51820)) || fail 'Reserved or invalid port.'
    case "$verb" in
        allow) ufw allow "$input";;
        deny) ufw deny "$input";;
        unallow) ufw --force delete allow "$input";;
        undeny) ufw --force delete deny "$input";;
    esac
}
security() {
    case "$1" in
        private)
            [[ ! -e $state/private && -f $state/enabled ]] || fail 'Enable the VPN first.'
            prove 0 private
            arm private
            restrict_ssh || { expire; fail 'Cannot enforce private SSH.'; };;
        confirm)
            read -r type started <"$state/trial" || fail 'No pending trial.'
            (( $(ticks)-started < 30000 )) || { expire; fail 'Trial expired.'; }
            prove "$started" "$type"
            if [[ $type == private ]]; then
                nft list table inet rsp_private >/dev/null
                touch "$state/private"
            else ufw status | grep -q '^Status: active'; fi
            rm "$state/trial"
            systemctl stop rsp-access-deadline.timer || true;;
        lan)
            if [[ -f $state/trial ]]; then expire; fi
            remove_table rsp_private
            rm -f "$state/private";;
        cancel|expire) expire; return;;
        firewall-on) firewall;;
        web-on|web-off) web_rule "$1";;
        firewall-off)
            [[ -e $state/ufw && ! -e $state/trial ]]
            web_rule firewall-off
            lan_firewall ""
            ufw --force disable
            rm "$state/ufw";;
        allow|deny|unallow|undeny) port;;
        guard-on|guard-off|scan|unblock) protection "$1";;
        *) fail 'Unknown network action.';;
    esac
    if [[ $1 != scan ]]; then audit "$1" "${input:-}"; fi
}
source "$base/protection.sh"
