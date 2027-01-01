#!/bin/bash
# Invoked exclusively from the owner-restricted project helper.
set -euo pipefail
export LC_ALL=C DEBIAN_FRONTEND=noninteractive
umask 077
cd /var/lib/rosplus-apps
fail() { echo "$1" >&2; exit 1; }
case $1 in
setup)
    if ! test -f managed; then
        if command -v docker || test -e /var/lib/docker || test -e /etc/docker/daemon.json; then
            fail 'Existing Docker installation detected. Refusing to take ownership.'
        fi
        touch managed
    fi
    apt-get update -o APT::Update::Error-Mode=any
    set -- -y --no-install-recommends --no-remove --no-upgrade install -- docker.io docker-compose openssl sqlite3 curl ca-certificates
    preview=$(apt-get -s "$@")
    awk '
        /^0 upgraded, [0-9]+ newly installed, 0 to remove/ {ok=1}
        $1=="Inst" && $3 !~ /^\(/ {bad=1}
        $1=="Remv" || $1=="Purg" {bad=1}
        END{exit (!ok || bad)}
    ' <<<"$preview" || fail 'Unexpected APT changes.'
    apt-get "$@"
    curl --fail --location --proto '=https' --retry 2 --max-time 240 -o proxy.tgz 'https://github.com/traefik/traefik/releases/download/v3.8.3/traefik_v3.8.3_linux_arm64.tar.gz'
    echo 'eba6d6d2ba625e757aa1c4eb0556aff69427939defa769199e45792d4b6dea23  proxy.tgz' | sha256sum -c -
    tar -xzf proxy.tgz traefik
    install -m755 traefik /usr/local/bin/rsp-traefik.new
    mv /usr/local/bin/rsp-traefik.new /usr/local/bin/rsp-traefik
    rm proxy.tgz traefik
    touch installed
    ;&
wake)
    test -f installed || fail 'Run rsp app setup first.'
    systemctl enable --now containerd docker.socket docker
    docker info >/dev/null
    ;;
sleep)
    test -f installed || fail 'Run rsp app setup first.'
    running=$(docker ps -q)
    test -z "$running" || fail 'Stop all containers first.'
    systemctl disable --now docker.socket docker containerd
    ;;
*) exit 2;;
esac
