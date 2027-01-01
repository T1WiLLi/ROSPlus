# Projects

Open **Projects** on the SSH desktop as the initial owner. The same operations are available through `rsp app --help` in the integrated terminal (F2). Keep direct access to the Pi available for kernel updates.

## Prepare the engine

For the Pi 4 memory controller, use a fresh 0.6.1 image or follow the [0.6.1 trial procedure](../changelog/v0.6.1.md) after the 0.6.0 kernel update. Docker can silently ignore memory limits without this controller.

Install the 0.6.0 kernel first and confirm the boot trial. Choose **Docker engine and Traefik → Install** or run `rsp app setup`. This downloads Debian Docker, Compose, SQLite and TLS tools and verifies a pinned Traefik 3.8.3 ARM64 archive. Setup starts Docker at boot. It refuses to take over an existing Docker installation. The initial installation requires internet connectivity and several hundred MiB of disk.

Run `rsp app status` to check the daemon. Stop all apps before `rsp app sleep` to disable Docker, its socket and containerd. Use `rsp app wake` to enable them again. The base image leaves the engine uninstalled. Traefik starts on the first routed deployment.

## Deploy a web service

1. In Security, enable WireGuard with the address clients will use. Register each client with its public key. Keep private keys on the clients. Application peers do not need administrative SSH access.
2. In Projects, choose **Create VPN app**. Enter a project, environment and app followed by a trusted ARM64 image reference and the container HTTP port. Example input is `shop/staging/api registry.example.org/team/api:1 8080`. Substitute a real registry and image. The service must listen on the container network and return a successful HTTP response on its health path.
3. Select the draft. Review WireGuard clients, choose **Draft • VPN clients**, and enter comma-separated names or `*` for every VPN peer. Use **Edit TOML** for replica count, budgets and environment settings. Saving a draft has no effect on the live route.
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
| `public` | Explicit opt-in to the separate HTTP listener on 127.0.0.1 port 9080. Configure your own HTTPS tunnel and public DNS separately. |

Use a unique hostname per app. Docker uses internal bridges in 10.201.0.0/16 with no published ports or internet egress. Reserve this address space. Up to 15 services share an environment, with up to eight replicas per app. Traefik runs under a dedicated account without Docker socket access. A route change briefly restarts the proxy. VPN access policies apply to ingress. Other containers in the same environment can communicate directly.

Deployments stage a digest-pinned revision and check HTTP on each replica before switching. A 200 MiB memory reserve is required above the candidate budget. `rsp app rollback ID` swaps back to the previous image and resource configuration while retaining current access, hostname, environment and secret references. Use `stop`, `start`, `restart` or `remove ID --confirm` to manage the deployment. Removal retains the draft, image cache, environment network and secrets. History retains up to 2,000 events globally.

This version targets stateless HTTP images. No source builds, custom host mounts, persistent database storage, registry login UI or automated Cloudflare provisioning are provided. A failed boot trial restores system files independently of Docker state.
