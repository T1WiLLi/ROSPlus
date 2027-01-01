#!/bin/bash
# Run in a disposable network namespace as root after exporting RSP_ROUTE_FIXTURE.
set -euo pipefail
test "$(readlink /proc/self/ns/net)" != "$(readlink /proc/1/ns/net)"
test -s routes.yml
ip link set lo up
for ip in 10.77.0.{1,2,3} 10.201.1.{2,3,18,19}; do ip addr add "$ip/32" dev lo; done
d=$(mktemp -d)
trap 'kill $(jobs -pr) 2>/dev/null || true; wait || true; rm -rf -- "$d"' EXIT
sed "s|/etc/rosplus/ingress|$d|g" routes.yml >"$d/file.yml"
openssl req -x509 -nodes -newkey ec -pkeyopt ec_paramgen_curve:P-256 -subj /CN=app0.example.org -addext subjectAltName=DNS:app0.example.org -keyout "$d/vpn.key" -out "$d/vpn.crt"
for i in 2 3 18 19; do
    mkdir "$d/$i"
    echo "$i" >"$d/$i/index.html"
    python3 -m http.server 8000 -b "10.201.1.$i" -d "$d/$i" > /dev/null 2>&1 &
done
./traefik --global.checknewversion=false --global.sendanonymoususage=false --providers.file.filename="$d/file.yml" --providers.file.watch=false --entrypoints.vpn.address=10.77.0.1:443 --entrypoints.tunnel.address=127.0.0.1:9080 &
vpn() {
    curl -s --max-time 4 --noproxy '*' --interface "10.77.0.$1" --resolve app0.example.org:443:10.77.0.1 --cacert "$d/vpn.crt" -H 'X-Forwarded-For: 10.77.0.2' https://app0.example.org/ -o "$d/result" -w '%{http_code}'
}
for i in {1..60}; do if [[ $(vpn 2) == 200 ]]; then break; fi; sleep 1; done
test "$(vpn 2)" = 200
a=$(cat "$d/result")
test "$(vpn 2)" = 200
b=$(cat "$d/result")
[[ $a$b == 23 || $a$b == 32 ]]
test "$(vpn 3)" = 403
for i in 0 1 2; do
    expected=404
    if [[ $i == 1 ]]; then expected=200; fi
    test "$(curl -s --noproxy '*' -H "Host: app$i.example.org" http://127.0.0.1:9080/ -o /dev/null -w '%{http_code}')" = "$expected"
done
echo 'VPN 200, alternating replicas, disallowed peer with forged XFF 403, tunnel 404/200/404'
