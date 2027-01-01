<p align="center">
  <img src="assets/banner.png" alt="ROSPlus — a pixel sunset over the mountains" width="100%">
</p>

<h1 align="center"><img src="assets/logo.png" alt="" width="48" align="absmiddle"> ROSPlus</h1>

<p align="center"><strong>A server desktop that runs inside your SSH session.</strong><br>
Built for Raspberry Pi 4 with Rust, a custom ARM64 kernel and Debian 12.</p>

<p align="center">
  <a href="https://github.com/T1WiLLi/ROSPlus/releases/latest"><strong>Download</strong></a> ·
  <a href="#first-boot">First boot</a> ·
  <a href="#desktop">Desktop</a> ·
  <a href="#updates">Updates</a> ·
  <a href="CONTRIBUTING.md">Contribute</a> ·
  <a href="PLAN.md">Roadmap</a>
</p>

ROSPlus boots from a microSD card and connects to Wi-Fi without a keyboard, display or Ethernet cable. SSH opens a mouse-friendly desktop with a real shell, a file browser and system tools. Close the session and the desktop exits. The server keeps running.

## First boot

You need a Raspberry Pi 4 Model B, a microSD card, a WPA2 network and an Ed25519 SSH key. Back up the card before writing to it.

1. Download **ROSPlus.img.xz** from [Releases](https://github.com/T1WiLLi/ROSPlus/releases/latest). [Verify the signed checksums](CONTRIBUTING.md#verify-a-release).
2. In Raspberry Pi Imager, choose the custom image and write it to the card. Skip Imager's OS customization.
3. On the FAT partition, copy `rsos.example.toml` to `rsos.toml`. Set the Wi-Fi country, SSID, password and your **public** key. Use the entire line from your `.pub` file. Keep your private key on your computer.
4. Insert the card, power on the Pi and allow a few minutes for filesystem expansion and initial setup.

```sh
ssh adminpi@rustserver.local
```

If you changed the username or hostname, substitute your values. Use `-i` to specify a key outside your SSH defaults. If mDNS fails, look up the Pi's IPv4 address in your router's DHCP leases. Check `rsos-status.txt` on the boot partition if setup stalls.

> **Hardware scope** — This build targets the Pi 4 Model B and private IPv4 networks. The minimal kernel omits USB, IPv6 and container support. Docker, VPN management and the firewall UI are [planned](PLAN.md).

## Desktop

Use a UTF-8 terminal with mouse support, at least 54 columns and 15 rows. Press **/** to find an app, **F1** for help or **F10** to release mouse capture. Drag a window title to snap it to an edge or corner. Windows keep their size as you navigate. Right-click a title to fit the current content.

| App | What you can do |
| --- | --- |
| **1** Terminal | Run Bash, scroll through 1,000 lines and paste from the desktop clipboard with Alt+V. |
| **2** Files | Right-click for file actions. Preview with cat, edit with Nano, pin with P, copy a path with Y or inspect properties with I. Press * for pinned items. |
| **3** Monitor | Inspect CPU, RAM, storage and network history. Filter by process name or PID with / and change sorting with S. |
| **4–6** Network, Logs, Maintenance | Check the Wi-Fi signal, review boot warnings and run diagnostics or confirmed repairs. |
| **7** Settings | Choose the language, wallpaper, accent, taskbar, units and Files start view. |
| **8** Services | Filter systemd units, inspect their logs and control supported services. |
| **9** Accounts | Create members and agents, manage SSH access and permissions, or archive an account. |
| **Security** | [Manage VPN clients, DNS, SSH protection and UFW](docs/security.md). |
| **0** Alerts | Test an HTTPS webhook and configure resource, service and SSH alerts. |
| **Updates** | Read release notes, stage a signed package, apply or roll back. |

Press **F2** for a terminal, **F3** for search, **F4** to close, **F5** to show the desktop and **F6** to cycle windows. **F7–F9** tile, minimize and maximize. **F12** disconnects. Closing a terminal or leaving the desktop may stop its jobs. Use systemd for persistent processes.

<details>
<summary>Personalization and files</summary>

Drag widgets and icons to move them. Click the clock for the calendar. Settings stores preferences in `$HOME/.rosplus.json`. The UTC offset is fixed across daylight saving changes.

Choose the built-in ROSPlus wallpaper, mountains or a custom image. Paste a direct HTTPS URL for PNG, JPEG or WebP and keep Settings open while loading. The limit is 8 MiB, 8,192 pixels per side and a 64 MiB decode budget. The cached image is at most 1280 × 720. Quality levels 8–10 require SIXEL and cell size reporting. Other terminals fall back to level 7.

In Files, use Alt+Left/Right for history, Backspace for the parent, Ctrl+L for a path, / to filter, H for hidden files, S to sort and R to reload. The preview reads up to 256 KiB. Nano opens text files up to 8 MiB. Press Ctrl+O and Enter to save, then Ctrl+X to exit.

</details>

## Notification center

Click the **✉** counter in the taskbar or press **F11**. If your terminal uses F11 for fullscreen, press **N** on the desktop. The panel keeps the latest 100 notifications per Linux account across SSH sessions. A filled dot means unread. Opening the panel or closing a banner leaves the unread count intact.

| Action | Shortcut |
| --- | --- |
| Browse the history | ↑ / ↓, Page Up / Page Down, Home / End or mouse wheel |
| Mark as read and open the source app | Enter or click the notification |
| Toggle read status | R or the card's status button |
| Mark all as read | A |
| Dismiss a single item | Delete or × |
| Clear history | C then Enter |
| Toggle Do not disturb | D |
| Close the panel | Esc |

Do not disturb hides banners and keeps collecting messages. System alerts, recovery events, management operations, wallpaper downloads and new GitHub releases use the [shared notification plugin](CONTRIBUTING.md#send-a-notification). Webhook alerts still follow the Alerts settings. The private inbox lives in `$HOME/.rosplus-notifications.json`.

## Updates

**Upgrading from 0.4.6 to 0.4.7** — Use the integrated terminal (F2). The older guided installer only applies single-file releases. Run `rsp update --download`, then `rsp update --check`. Verify that the package is version 0.4.7 with only `rsp` and `rsp-manage`. Run `rsp update`, close the terminal, then open Updates and reload the desktop. Confirm within five minutes. If the old installer already staged this package, start with the check.

The desktop checks GitHub at startup and hourly. Open **Updates** from the notification or the taskbar. Review the release notes, save your work and close all other windows, including minimized terminals. Choose **Install update**. ROSPlus downloads the signed **ROSPlus.rsp** package, verifies it, installs it and reloads the desktop on the same SSH connection. The progress bar shows measured bytes during downloads and activity during other steps.

Once the new desktop appears, choose **Keep this version** within five minutes of installation. Otherwise the recovery timer restores the previous files. If SSH drops, reconnect and open Updates. Advanced options include package inspection, history, manual installation, kernel trials and rollback. The guided flow accepts the desktop alone or the desktop with its signed account helper.

When upgrading from 0.4.4 or 0.4.5, use the original download, check and install actions, reconnect and confirm within five minutes. The new workflow becomes available after installation.

The desktop package leaves the card, kernel, login program and system helper in place. Set `trust_official_updates = false` before first boot to trust only local signing keys. A release must be newer than the installed version. In the integrated terminal, `rsp update --github` shows release notes and `rsp update --download` stages the package.

<details>
<summary>Existing installations, manual updates and recovery</summary>

For 0.4.2 or 0.4.3 with a trusted release key, use a binary-safe shell such as Bash to transfer the downloaded package. Adjust the destination to your account.

```sh
pi=adminpi@rustserver.local
ssh -T "$pi" rsp update --stage < ROSPlus.rsp
ssh "$pi" rsp update --check
ssh "$pi" rsp update
ssh "$pi" rsp status --json
# Only confirm after checking the new version and connectivity.
ssh "$pi" rsp confirm
ssh "$pi" rsp update --history
```

`rsp rollback` restores the last backup once. For local builds, `update-rsp.ps1` signs a desktop binary and checks SSH before confirming. Use `-StageOnly` for manual approval. `send-system.ps1` stages a versioned directory with a maximum signed size of 128 MiB. Kernel trials require `rsp update --boot` and confirmation on reconnect.

Pre-0.4.2 installations require the original offline migration kit with the signed files in `dist/0.4.2`. Back up the card, mount its ext4 root under Linux and run `sudo bash migrate-042.sh /mnt/rosplus-root` with the correct mount path. This includes the 0.4.1 migration. The initial backup is kept under `/var/lib/rosplus-before-042`.

</details>

## Administration

```powershell
$pi = @('-i', "$HOME\.ssh\rsos_pi4", 'adminpi@rustserver.local')
ssh @pi rsp status --json | ConvertFrom-Json
ssh @pi rsp doctor
ssh @pi rsp logs
```

Reported memory usage is MemTotal minus MemAvailable. Sizes are bytes and rates are bytes per second. Process RSS can include shared pages. `rsp repair` only restarts failed monitored units. Use `rsp --help` in the integrated terminal for available commands.

### Projects in 0.7.0

Choose **Projects → Static website**, enter a project name and edit the homepage. Review the VPN draft and choose **Deployments → Deploy**. The other starters cover HTTP diagnostics, GitHub Dockerfiles and a restricted Compose JSON import. The **Docker** app shows engine inventory and live resource use.

Deploy ARM64 HTTP services from **Projects** or `rsp app`. Each environment has a private Docker network. Choose WireGuard clients per app, set CPU and RAM budgets, and route healthy replicas through Traefik. The engine is installed on demand.

Read the [kernel upgrade instructions](changelog/v0.6.0.md) and the [Projects guide](docs/projects.md) before setup.

### Upgrading to 0.5.0

Follow the [kernel trial and recovery steps](changelog/v0.5.0.md) before using the new Security app. This release requires a reboot. Use the integrated terminal for the trial.

### Account access

The owner can create a member in **Accounts**. Select the new login, install an Ed25519 public key or set a password, then choose a login method. New members start with SSH disabled. Both methods use SSH on the existing private IPv4 networks. Choosing **key OR password** permits either credential independently. Use key-only where possible. Changing the SSH mode does not erase a previously configured local password.

| Role | Access |
| --- | --- |
| Member | Desktop and local terminal as a regular Linux user |
| Observer | Member plus privileged diagnostic and warning log reports |
| Agent | Ed25519 key only, forced JSON status without a terminal |

Revocation removes the key and locks the password for future logins. End existing sessions before deletion. The helper only deletes identities it created and archives member homes under `/home/.rosplus-archive/<login>-<uid>`. It never deletes the agent home directory. The owner, root and accounts managed elsewhere are protected.

Keep admin keys private. An administrator can open a shell. Restricted agents can only request JSON status. Revoking a key blocks new connections. Alerts are opt-in and store their webhook URL in `$HOME/.rsp-alerts.json` with mode 0600. Alerts sample every 30 seconds and report recoveries. High traffic alone does not establish a DDoS attack.

## Build from source

Use Linux or Ubuntu under WSL with Rust installed through rustup, an ext4 build directory and ARM64 binfmt support. The build uses sudo for filesystem assembly.

```sh
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential curl flex bison bc libssl-dev libelf-dev binutils-aarch64-linux-gnu cpp-13-aarch64-linux-gnu libgcc-13-dev-arm64-cross libc6-dev-arm64-cross debootstrap debian-archive-keyring qemu-user-static qemu-system-arm cpio dosfstools mtools e2fsprogs fdisk kmod openssh-client xz-utils
rustup target add aarch64-unknown-linux-musl
bash build.sh
```

The build writes an image and a versioned distribution under `dist/`. QEMU checks boot services and loopback SSH with synthetic credentials. Physical Wi-Fi and memory use require a Pi.

See the [kernel source](https://github.com/raspberrypi/linux/tree/db05c4420caaaac9346a91f9f7380fc96ed0a62d) and [configuration script](kernel.sh). Firmware terms are in `LICENCE.broadcom` on the boot partition. Debian package copyright files are under `/usr/share/doc`.

[Contributor guide](CONTRIBUTING.md) · [Report a bug](https://github.com/T1WiLLi/ROSPlus/issues/new/choose) · [Report a vulnerability](SECURITY.md)
