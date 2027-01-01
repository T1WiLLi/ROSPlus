# Projects

Open **Projects** on the SSH desktop as the initial owner. The same operations are available through `rsp app --help` in the integrated terminal (F2). Keep direct access to the Pi available for kernel updates.

## Prepare the engine

For the Pi 4 memory controller, use a fresh 0.6.1 image or follow the [0.6.1 trial procedure](../changelog/v0.6.1.md) after the 0.6.0 kernel update. Docker can silently ignore memory limits without this controller.

Install the 0.6.0 kernel first and confirm the boot trial. Choose **Docker engine and Traefik → Install** or run `rsp app setup`. This downloads Debian Docker, Compose, SQLite and TLS tools and verifies a pinned Traefik 3.8.3 ARM64 archive. Setup starts Docker at boot. It refuses to take over an existing Docker installation. The initial installation requires internet connectivity and several hundred MiB of disk.

Run `rsp app status` to check the daemon. Stop all apps before `rsp app sleep` to disable Docker, its socket and containerd. Use `rsp app wake` to enable them again. The base image leaves the engine uninstalled. Traefik starts on the first routed deployment.

## Deploy a web service

1. In Security, enable WireGuard with the address clients will use. Register each client with its public key. Keep private keys on the clients. Application peers do not need administrative SSH access.
2. In Projects, choose **Create VPN app**. Enter a project, environment and app followed by a trusted ARM64 image reference and the container HTTP port. Example input is `shop/staging/api registry.example.org/team/api:1 8080`. Substitute a real registry and image. The service must listen on the container network and return a successful HTTP response on its health path.
3. Select the draft. In **Settings**, review WireGuard clients, choose **Draft • VPN clients**, and enter comma-separated names or `*` for every VPN peer. Set resources, domain, environment variables, storage and secret references here. Use **Edit TOML** for advanced changes. Saving a draft has no effect on the live route.
4. Preview the draft and deploy. Check **Active configuration**, resource usage, logs and deployment history. Connect through WireGuard using the generated hostname. Retrieve the public CA certificate with `rsp app ca` over your verified SSH session and configure trust in the intended client only. The private CA key stays on the Pi. VPN certificates are issued for one year and regenerated on route changes. Redeploy before expiry.

Equivalent terminal commands after WireGuard setup

```sh
rsp app init shop/staging/api registry.example.org/team/api:1 8080
rsp app edit shop/staging/api
rsp app plan shop/staging/api
rsp app deploy shop/staging/api
rsp app info shop/staging/api
rsp app stats shop/staging/api
rsp app history shop/staging/api
```

Draft location is `~/.config/rosplus/projects/shop/staging/api.toml`. Example

```toml
image = "registry.example.org/team/api:1"
port = 8080
hostname = "api.staging.shop.home.arpa"
access = "vpn"
clients = ["alice", "phone"]
replicas = 2
memory_mib = 96
cpu = 0.5
health_path = "/health"

[env]
MODE = "staging"

[secrets]
TOKEN = "shop/staging/token"
```

Store the example token before deployment using the masked Projects field or `rsp app secret shop/staging/token < /path/to/private-file`. Redeploy after rotation. A read-only file appears at `/run/secrets/TOKEN`, with its path in `TOKEN_FILE`. Values are stored on disk under a root-only directory. Protect backups. Keep secrets out of ordinary environment variables, manifests and application logs. Log filtering is best effort.

## Exposure and lifecycle

| Access | Path |
| --- | --- |
| `vpn` (default) | Private DNS → 10.77.0.1 port 443 → Traefik → healthy replicas. Omit clients for all WireGuard peers. Named lists select exact peer addresses. |
| `internal` | Docker network only. Same-environment containers share a trust boundary. |
| `lan` | HTTPS on the configured wired or Wi-Fi IPv4 address, port 443. Requires a private /24. ROSPlus-managed UFW allows only that subnet on that interface and removes its tagged rule after the last LAN route stops. Configure local DNS and trust the same private CA as VPN clients. |
| `public` | Explicit opt-in to a separate HTTP listener on 127.0.0.1 port 9080. Use a trusted HTTPS tunnel and public DNS. |

Use a unique hostname per app. Docker uses internal bridges in 10.201.0.0/16 with no published ports or internet egress. Reserve this address space. Up to 15 services share an environment, with up to eight replicas per app. Traefik runs under a dedicated account without Docker socket access. A route change briefly restarts the proxy. VPN access policies apply to ingress. Other containers in the same environment can communicate directly.

Deployments stage a digest-pinned revision and check HTTP on each replica before switching. A 200 MiB memory reserve is required above the candidate budget. `rsp app rollback ID` swaps back to the previous image and resource configuration while retaining current access, hostname, environment and secret references. Use `stop`, `start`, `restart` or `remove ID --confirm` to manage the deployment. Removal retains the draft, image cache, environment network and secrets. History retains up to 2,000 events globally.

## Starters

Choose a card in Projects. Static and test services accept a short name such as `demo` for `demo/prod/web`, or a full ID. All starters create VPN drafts. Review each draft before deploying. Without WireGuard, a VPN deployment fails closed.

* **Static website** opens Nano. Put additional public assets in `~/.config/rosplus/projects/demo/prod/web.site/` beside index.html. ROSPlus snapshots up to 256 regular files totaling 2 MiB. Use letters, digits, underscores, dashes and periods. Hidden files and links are rejected. Only place public content here. The previous revision keeps its own snapshot.
* **Test HTTP service** uses traefik/whoami. It reflects request details, so keep it private.
* **GitHub** accepts `demo/prod/web owner/repo 8080`. Use lowercase. Copy the generated workflow to `.github/workflows/publish.yml` in that repository. It builds the root Dockerfile on an ARM64 runner on pushes to main. Ensure the package is publicly readable and the image contains no secrets. Deploy once and explicitly enable auto-deployment in Deployments. The timer checks the approved tag every five minutes plus jitter. Only use trusted publishers. The timer skips stopped apps. Manual redeployment, removal or rollback disables tracking. Re-enable after review. Persistent, digest-pinned and static apps cannot enable tracking.
* **Import Compose JSON** takes `demo/dev /path/compose.json`. Example input follows. Only the services map with image, one quoted exposed port and optional string environment map is supported. Convert YAML to this subset first. Unsupported fields are rejected. Each service becomes an independent draft with its own rollout.

```json
{"services":{"web":{"image":"nginxinc/nginx-unprivileged:stable-alpine","expose":["8080"],"environment":{"MODE":"demo"}}}}
```

## Operations

Select an app and click the tabs or press 1, 2 or 3 for Overview, Deployments or Settings. The owner can open a shell on replica zero if the image includes /bin/sh. Logs and usage refresh every five seconds while open. Docker shows host-wide inventory. Its cleanup only removes unused ROSPlus networks. Images, volumes and external containers are retained.

For persistent storage set `data_path` to `/data`, `/app/data` or `/var/lib/app`. The named volume belongs to one app ID and supports one replica. Stop the current writer before redeployment. Reusing the same ID reuses the volume. Back up data before deploying or rolling back. Rollback restores code, not volume contents. Ensure the image user can write to the chosen path.

## Optional Cloudflare

Supply your own remotely managed tunnel and install a recent cloudflared at `/usr/bin/cloudflared` with [token file support](https://developers.cloudflare.com/tunnel/reference/run-parameters/). Only trust a tunnel administrator who may access local services on this machine. Configure a hostname pointing to `http://127.0.0.1:9080` with the original Host header, and enable edge HTTPS. In Projects → Docker, enter the tunnel token in the masked field. Stopping the connector removes its local token and affects every route on this connector.

Set the domain and public mode on the intended draft, then deploy. If no DNS record already exists, use **Publish Cloudflare DNS** on that live app to create a [proxied CNAME](https://developers.cloudflare.com/tunnel/routing-to-tunnel/dns/) using the zone ID, tunnel UUID and a zone-scoped DNS edit token separated by spaces. The DNS token is used once. Existing records are never overwritten. Remove records and tunnel routes separately in Cloudflare. Changing back to VPN removes the public Traefik route on deployment.
