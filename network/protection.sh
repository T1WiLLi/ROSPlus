# Journal input is restricted to root-owned OpenSSH records. Keep bans temporary.
ensure_set() {
    if nft list set inet rsp_auth blocked >/dev/null 2>&1; then return; fi
    nft -f - <<'EOF'
table inet rsp_auth {
 set blocked { type ipv4_addr; flags timeout; timeout 15m; size 2048; }
 chain input {
  type filter hook input priority -115; policy accept;
  ip saddr @blocked tcp dport 22 ct state new drop
 }
}
EOF
}
scan() {
    [[ -e $state/monitor ]] || return 0
    ensure_set
    local ip
    while read -r ip; do
        [[ $ip =~ ^[0-9]{1,3}(\.[0-9]{1,3}){3}$ && $ip != 127.* && $ip != 10.77.0.* ]] || continue
        if ! nft get element inet rsp_auth blocked "{ $ip }" >/dev/null 2>&1; then
            nft add element inet rsp_auth blocked "{ $ip timeout 15m }"
            audit ssh-block "$ip"
        fi
    done < <(journalctl -b --since '5 minutes ago' -n 5000 -o cat --no-pager _UID=0 _COMM=sshd |
        awk '/^Failed (publickey|password) for / {
                 for(i=NF-3;i>=2;i--) if($i=="from" && $(i+2)=="port" && $(i+3)~/^[0-9]+$/){
                     count[$(i+1)]++
                     break
                 }
             }
             END {for(ip in count)if(count[ip]>=6)print ip}')
}
protection() {
    case "$1" in
        scan) scan;;
        guard-on)
            ensure_set
            cat >/etc/systemd/system/rsp-ssh-scan.service <<'EOF'
[Unit]
Description=ROSPlus SSH failure scan
[Service]
Type=oneshot
ExecStart=/bin/bash /etc/rosplus/config/network.sh scan
EOF
            cat >/etc/systemd/system/rsp-ssh-scan.timer <<'EOF'
[Timer]
OnBootSec=20s
OnUnitActiveSec=30s
AccuracySec=3s
[Install]
WantedBy=timers.target
EOF
            touch "$state/monitor"
            systemctl daemon-reload
            systemctl enable --now rsp-ssh-scan.timer;;
        guard-off)
            systemctl disable --now rsp-ssh-scan.timer
            rm -f "$state/monitor"
            remove_table rsp_auth;;
        unblock)
            read_input
            [[ $input =~ ^[0-9]{1,3}(\.[0-9]{1,3}){3}$ ]] || fail 'Expected IPv4.'
            nft delete element inet rsp_auth blocked "{ $input }";;
    esac
}
