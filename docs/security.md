# Security and networking

## Upgrade from 0.4.6 or 0.4.7

The legacy updater can mistake the architecture tag in an APT simulation for a package replacement. If the update stops with **APT would change existing packages**, verify the planned transaction first. From an authorized administrator terminal, run:

```sh
apt-get -s --no-remove --no-upgrade --no-install-recommends install ufw nftables dnsmasq-base wireguard-tools
```

Proceed only with additions. If you have unrestricted sudo access, run the same command with sudo and without `-s`, then retry the signed update. Do not approve upgrades or removals as part of this migration.

For installations with only the ROSPlus administrator dispatcher, the release signer can create a temporary **0.4.8 preflight** with `prepare-network.ps1 -Key <trusted-key> -OutFile <path>`. This package adds a single fixed, no-argument maintenance action. Use it only on a clean 0.4.6 or 0.4.7 system with a recent APT index. It replaces the previous update rollback slot.

1. Stage the signed preflight using the normal binary-safe transport, check for a single `rsp-admin` file and run `rsp update`.
2. Within five minutes, run `sudo -n /usr/local/lib/rosplus/admin prepare-network` in the integrated terminal. Wait for `RSP_PREREQUISITES_OK`.
3. Run `rsp rollback` to restore the original dispatcher. Never confirm the temporary package. Check the restored release with `rsp update --check`. APT additions remain installed.
4. Stage the official 0.5.0 package again and follow the [kernel trial instructions](../changelog/v0.5.0.md).

Open **Security** on the desktop or run `rsp security --help` in its terminal. Only the owner can run privileged network commands. All features below start disabled. Installing the update leaves existing SSH access in place.

## Application access

Choose an endpoint that clients can reach over UDP 51820. If the server is behind a router, external clients need a route to that port. Check that 10.77.0.0/24 is unused. Generate a key pair in the client WireGuard app. Keep the private key on that device.

```sh
rsp security vpn-on pi.example.org
rsp security peer-add phone PUBLIC_KEY
rsp security profile phone
rsp security dns-add wiki.home.arpa
rsp security status
```

Use the returned template with the device's own private key. The VPN routes only 10.77.0.1/32. Application profiles can reach private DNS and HTTPS at that address. They cannot forward through the Pi or connect to its SSH port. A DNS entry maps a hostname to the VPN address. It does not install an application, set up a certificate or publish a route. The private resolver only answers local names. For other domains, use split DNS on the client or omit the DNS line and configure per-domain resolution separately.

To revoke access, use `rsp security peer-remove phone`. Remove a name with `rsp security dns-remove wiki.home.arpa`. Stopping the VPN keeps saved profiles. Back up the private server key and peer database under `/var/lib/rosplus-network` securely.

## Server administration

1. Keep your current session open. Add a separate administrator device using `rsp security admin-add laptop PUBLIC_KEY`.
2. Establish the tunnel. Open a fresh SSH session as the owner to 10.77.0.1. Use the desktop terminal for upgraded systems with the older stable login helper.
3. Run `rsp security private --confirm` within five minutes of login. This blocks new LAN SSH connections. Open another SSH connection through the VPN without reusing an existing SSH control socket.
4. From the new session run `rsp security confirm` within five minutes. Use `rsp security cancel` or wait for automatic recovery to undo an unconfirmed trial. An unconfirmed reboot also restores LAN access.
5. Use `rsp security lan` before removing administrator peers or stopping the VPN. Keep a spare admin device. Once confirmed, losing every admin key may require physical access.

## Firewall, SSH protection and audit

Run `rsp security firewall-on --confirm` to enable UFW with SSH, WireGuard and private ingress rules. Confirm from a second SSH connection as above. The helper refuses to take over an already active unmanaged UFW installation. Cancellation disables the newly enabled firewall. Added rules remain in UFW's inactive configuration.

The initial rules allow TCP 22 for SSH, UDP 51820 for WireGuard, and DNS 53 and HTTPS 443 on the VPN interface. Existing custom rules can still apply. Inspect the ordered rules under **Security → Firewall**.

After confirming UFW, choose **Allow public web traffic** or run `rsp security web-on --confirm` to add one inbound TCP 80/443 rule for any source. This can expose host services already listening on those ports. It does not publish a container, change Traefik listeners or grant access to VPN-only apps. Use **Remove ROSPlus public web rule** or `rsp security web-off --confirm` to remove the tagged pair. Separate rules may still permit access. Review the resulting rules.

Use `allow`, `deny`, `unallow` and `undeny` with a port and protocol such as `8080/tcp`. Ports 22, 53 and 51820 are reserved. UFW controls host traffic. Container forwarding requires separate enforcement.

Enable temporary SSH bans with `rsp security guard-on`. The timer checks recent OpenSSH failures every 30 seconds. Loopback and VPN sources are exempt. Use `rsp security unblock 192.168.1.23` for manual recovery and `rsp security guard-off` to stop protection. Review recent actions with `rsp security audit`. The local history retains up to 500 entries and shows the latest 80. It does not store client private keys.

See [WireGuard](https://www.wireguard.com/quickstart/), [UFW](https://manpages.debian.org/bookworm/ufw/ufw.8.en.html) and [dnsmasq](https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html) for underlying tool behavior.
