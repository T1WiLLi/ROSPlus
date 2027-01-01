#!/bin/bash
# Mock the privileged command. Never touch the host firewall.
set -euo pipefail
base=network
state=$(mktemp -d)
trap 'rm -f "$state/ufw" "$state/trial"; rmdir "$state"' EXIT
fail() { exit 1; }
ufw() {
    if [[ $1 == status ]]; then printf 'Status: active\n%s\n' "$fixture"; else printf '%s\n' "$*"; fi
}
source "$base/security.sh"
fixture='10.77.0.1 443/tcp on rsp0 ALLOW Anywhere'
if (web_rule web-on); then exit 1; fi
touch "$state/ufw" "$state/trial"
if (web_rule web-on); then exit 1; fi
rm "$state/trial"
[[ $(web_rule web-on) == "allow proto tcp from any to any port 80,443 comment ROSPlus-Web" ]]
if (web_rule web-off); then exit 1; fi
fixture="80,443/tcp      ALLOW       Anywhere   # ROSPlus-Web
80,443/tcp (v6)      ALLOW       Anywhere (v6)   # ROSPlus-Web"
[[ $(web_rule web-off) == "--force delete allow proto tcp from any to any port 80,443" ]]
if (web_rule web-on); then exit 1; fi
fixture="80,443/tcp ALLOW Anywhere # Custom"
if (web_rule web-off); then exit 1; fi
if (web_rule web-on); then exit 1; fi
echo "Web firewall tests passed"
