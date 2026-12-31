#!/bin/bash
# Signed entry point installed under /etc/rosplus/config, never sourced from HOME.
set -Eeuo pipefail
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
umask 077
cd /
[[ $EUID == 0 && $# == 1 ]]
verb=$1
base=/etc/rosplus/config
state=/var/lib/rosplus-network
install -d -m700 "$state" "$state/peers" "$state/names"
exec 9>/run/rsp-network.lock
flock -w 10 9
fail() { echo "$1" >&2; exit 1; }
audit() {
    printf '%s %s %s %s\n' "$(date -u +%FT%TZ)" "${SUDO_USER:-system}" "$1" "${2:-}" >>"$state/audit"
    if (( $(wc -l <"$state/audit") > 500 )); then
        tail -400 "$state/audit" >"$state/new.log"
        mv "$state/new.log" "$state/audit"
    fi
}
owner=$(cat /var/lib/rsos/pending)
[[ -n $owner && ( -z ${SUDO_USER:-} || $SUDO_USER == "$owner" ) ]] || fail 'Owner required.'
case "$verb" in
    boot|expire|scan) [[ -z ${SUDO_USER:-} ]] || fail 'System action only.';;
    *) [[ $verb =~ ^[a-z-]{2,32}$ ]] || exit 2;;
esac
read_input() {
    IFS= read -r input || true
    [[ ${#input} -le 350 && ! $input =~ [[:cntrl:]] ]] || fail 'Invalid input.'
}
shopt -s nullglob
source "$base/vpn.sh"
if [[ -f $base/security.sh ]]; then source "$base/security.sh"; fi
case "$verb" in
    status)
        if ip link show rsp0 >/dev/null 2>&1; then
            echo "WireGuard   10.77.0.1/24   UDP 51820"
            wg show rsp0 latest-handshakes
        else echo 'WireGuard   OFF'; fi
        for f in "$state"/peers/*; do read -r ip role key <"$f"; echo "${f##*/}   $role   $ip"; done
        for f in "$state"/names/*; do echo "${f##*/}   10.77.0.1"; done
        if declare -F security_status >/dev/null; then security_status; fi;;
    audit) tail -80 "$state/audit" 2>/dev/null || echo 'No events';;
    vpn-on|vpn-off|peer-add|admin-add|peer-remove|profile|dns-add|dns-remove|boot) vpn "$verb";;
    *) security "$verb";;
esac
