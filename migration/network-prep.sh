# Included exclusively in the signed, temporary preflight package.
# Do not accept additional arguments or package names.
if [ "$#" = 1 ] && [ "$1" = prepare-network ]; then
    export LC_ALL=C DEBIAN_FRONTEND=noninteractive
    set -- -y --no-install-recommends --no-remove --no-upgrade install -- ufw nftables dnsmasq-base wireguard-tools
    preview=$(apt-get -s "$@")
    printf '%s\n' "$preview" | awk '
        /^0 upgraded, [0-9]+ newly installed, 0 to remove/ {ok=1}
        $1=="Inst" && $3 !~ /^\(/ {bad=1}
        $1=="Remv" || $1=="Purg" {bad=1}
        END{exit (!ok || bad)}
    ' || { echo 'Unexpected APT changes.' >&2; exit 1; }
    apt-get "$@"
    for p in ufw nftables dnsmasq-base wireguard-tools; do
        dpkg-query -W -f='${Status}\n' "$p" | grep -qx 'install ok installed'
    done
    echo RSP_PREREQUISITES_OK
    exit
fi
