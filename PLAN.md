# ROSPlus roadmap

ROSPlus targets a headless Raspberry Pi 4. A minimal Debian base provides APT and systemd. A Rust desktop manages the machine over SSH. Keep the idle system close to 100 MB so applications can use the rest. This is a measurement target, not a guaranteed ceiling.

## Current foundation

| Milestone | Delivered |
| --- | --- |
| 0.1 | Custom ARM64 kernel, Wi-Fi, DHCP, host keys and SSH from microSD |
| 0.2 | Filesystem expansion, system metrics and restricted SSH entry point |
| 0.3 | Window manager, terminal PTY, mouse support, snapping, profiles, localization and app registry |
| 0.4–0.4.1 | Files, Nano, service controls, process inspection, restricted accounts and alerts |
| 0.4.2–0.4.3 | Signed remote updates, recovery timer, stable login helper and compact power menu |
| 0.4.4 | Public image, GitHub releases, notifications, file pins, context menus, explicit window sizing and wallpaper selection |

See the [user guide](README.md) for current capabilities. The following work is planned. Recheck the estimates against measurements before starting each stage.

## Memory and storage

1. Measure after cold boot with Wi-Fi and SSH, first targeting 60 MB for this base. Measure again with the desktop open and closed.
2. Record MemAvailable, memory pressure, swap activity, OOM events and per-process RSS at idle, during a deployment and under application load. Shared pages can appear in multiple RSS figures.
3. Benchmark Docker, Traefik and DNS separately. If the budget is exceeded, offer a smaller profile using native systemd services. Never hide the cost of required daemons.
4. Keep builds on a workstation or CI. Bound log retention and avoid continuous writes to microSD. Initially aim for at least 200 MiB available under normal load. Announce downtime if two revisions cannot coexist during an upgrade.

## Access and networking

Give each person or agent a separate account and key. Keep agents out of sudo and the Docker group. Limit their capabilities to approved commands and projects.

### Application access

Default new web apps to VPN-only access. Choose exposure per app and environment in the deployment manager. Enabling WireGuard or changing an app's exposure must leave existing LAN access to SSH and the ROSPlus desktop unchanged. App peers receive no server administration access by default.

| Exposure | Intended request path |
| --- | --- |
| Internal | Per-project, per-environment network without an ingress route |
| Private web app by default | WireGuard peer → private DNS → Pi VPN address → private Traefik HTTPS entry point |
| Explicitly public | Cloudflare DNS → Cloudflare Tunnel → dedicated loopback Traefik entry point |

Manage WireGuard peers, UFW rules and private DNS together. Start WireGuard before dependent services. Bind private DNS and private ingress to the VPN. Use dnsmasq for private resolution. Generate Traefik files without granting Docker socket access. Publish web backends only on loopback. Keep database ports private and reject ambiguous routes.

Use zone-scoped Cloudflare credentials. Support ACME DNS-01, renewal tests and wildcard certificates for private names. DNS does not authorize access. To move a public app behind the VPN, remove and verify the public route first, then remove its Cloudflare mapping and enable private ingress. Fail closed and report unfinished steps.

Test from the Internet, LAN and VPN after reboot, including direct container ports and private hostnames sent to public ingress. Test both IP families when supported. Verify Docker forwarding behavior separately from UFW host rules.

### Optional VPN-only server administration

Keep **Require VPN for server administration** off by default. This setting covers SSH and the ROSPlus desktop independently of application exposure.

1. Warn that enabling the setting will block new LAN logins. Require explicit confirmation and at least one enabled WireGuard profile linked to an administrator. Enforce these checks in the privileged helper for both UI and CLI.
2. Require a fresh administrator SSH login through that profile to the Pi's VPN address. A saved profile or a recent handshake alone is insufficient.
3. Arm a persistent five-minute rollback before applying temporary restrictions. Preserve the WireGuard endpoint and current session. Require a new administrator login and confirmation over the VPN after applying the rules. Restore the previous rules on timeout, failure or an unconfirmed reboot.
4. While enabled, block changes that would remove the last working administrator profile or its account. Verify a replacement first or restore LAN administration before revocation.

Test app-only peers, missing and inactive profiles, cancellation, stale sessions, failed verification, reboot recovery and replacement of the last administrator profile.

## Projects and deployment

Add kernel support for namespaces, memory control groups, networking and container storage before introducing Docker. Store validated project and environment declarations in TOML. Keep deployment history and a bounded notification queue in SQLite. Keep recent samples in memory.

Proposed CLI, pending implementation:

```sh
rsp vpn add laptop
rsp app plan store/prod/api
rsp app deploy store/prod/api
rsp app logs store/prod/api
rsp app rollback store/prod/api
```

Proposed service manifest:

```toml
image = "registry.example.com/store/api:1.2.0"
port = 8080
memory_mib = 96
cpu = 0.5
replicas = 1
health_path = "/health"
hostname = "api.private.example.com"
access = "vpn"

[env]
LOG_LEVEL = "info"

[secrets]
DB_PASSWORD = "store/prod/db-password"
```

Choose limits from measured peaks. Track actual image digests and retain the previous revision. Image rollback does not undo migrations or restore data. Test volume backups on a spare card. Allow load balancing only when replicas fit the memory budget.

Generate Compose files from validated settings. Reject arbitrary host mounts, privileged containers and host networking. Recheck privileges at the system helper boundary. Record actor, action, target and result. Mount restricted secret files only into the services that need them. Exclude values from logs, previews and exports.

## Database browser

Open Databases from the desktop or use the proposed `rsp db` command. Run the client only during the session, using a local address or Unix socket. Start with PostgreSQL. Use a restricted read-only role, masked prompts or secret references and no password history.

Keep a common adapter for schema browsing, table metadata, paginated rows, typed filters and query cancellation. Use parameterized values and validated identifiers. Show NULL separately from empty strings. Bound query times and result sizes. Add other engines through separate adapters.

Test a million-row table in pages of 100, filter and cancel queries, verify writes fail and measure memory while browsing. Check that the client exits when its window closes.

## Alerting and recovery

Start with sustained low memory, disk usage above 85%, repeated SSH failures, service restart loops and traffic spikes. Tune thresholds using real measurements. Send HTTPS POST events with timeouts, deduplication, retries and recovery notices. A disconnected Pi cannot send a webhook. Test outages and retry behavior.

## Original effort estimates

These estimates cover the whole Docker-based project for one experienced Rust/Linux developer, including completed work. They exclude ongoing maintenance, further memory research, an external relay, arbitrary TCP protocols, additional SQL engines and a custom init system.

| Work | Hours | Acceptance check |
| --- | ---: | --- |
| Image and measurements | 20–48 | Boot on hardware and verify ARM64, storage, APT, UDP and memory accounting |
| Console | 10–18 | Inspect status in the desktop and JSON, then restore the client terminal on exit |
| Access | 10–20 | Test keys, VPN peers, firewall rollback and revocation |
| First private app | 16–34 | Verify HTTPS on mobile data with the VPN and deny access without it |
| Projects | 30–55 | Isolate environments, test secrets, health checks and rollback |
| Public ingress | 15–30 | Preview DNS changes and verify public-to-private transitions |
| Alerts | 15–30 | Exercise sustained thresholds, webhook failures and recovery |
| Delivery | 20–45 | Upgrade, reboot and restore an encrypted off-device backup |
| Database browser | 20–40 | Ship a read-only PostgreSQL browser and adapter interface |
| **Total** | **156–320** | First four stages account for 56–120 hours |

## Technical references

- [Pi kernel](https://www.raspberrypi.com/documentation/computers/linux_kernel.html), [debootstrap](https://manpages.debian.org/trixie/debootstrap/debootstrap.8.en.html), [Buildroot](https://buildroot.org/downloads/manual/manual.html)
- [Docker on Debian](https://docs.docker.com/engine/install/debian/), [Docker and UFW](https://docs.docker.com/engine/network/packet-filtering-firewalls/#docker-and-ufw), [resource limits](https://docs.docker.com/engine/containers/resource_constraints/), [privileges](https://docs.docker.com/engine/install/linux-postinstall/)
- [OpenSSH restrictions](https://man.openbsd.org/sshd.8), [Traefik entry points](https://doc.traefik.io/traefik/reference/install-configuration/entrypoints/)
- [Cloudflare DNS](https://developers.cloudflare.com/api/dns/records/methods/create/), [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/private-net/cloudflared/), [DNS-01](https://letsencrypt.org/docs/challenge-types/)
