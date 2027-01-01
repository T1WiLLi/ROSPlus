# Contributing to ROSPlus

Start from an up-to-date `main`. Create a branch and open a pull request in English. Explain what users will notice, how you tested the change and any migration or recovery steps. Remove private keys, real credentials and hardware identifiers from examples.

**Review policy** — Contributor pull requests need approval from [@T1WiLLi](https://github.com/T1WiLLi), the code owner for every path. New commits dismiss stale approvals. Resolve review conversations and pass **ROSPlus CI** before merging with a merge commit to preserve the branch history. Only the repository administrator can use the review exception for their own PR. The CI requirement applies independently.

## Local checks

Use Linux or WSL with a current stable Rust toolchain. Keep `assets/`, `lib/`, `.github/release-signers`, `rsos.example.toml` and the Cargo files in the build tree.

```sh
bash fmt.sh
bash fmt.sh --check
cargo test --locked
```

The formatter also covers modules discovered through the app registry. For UI changes, test both languages, mouse and keyboard, small windows, snapping and cancellation. For system changes, describe required privileges and demonstrate rollback. Follow the [build instructions](README.md#build-from-source) for ARM64.

## Architecture

`src/main.rs` configures a new Pi. `src/bin/rsp.rs` serves the CLI and desktop. `src/bin/rsp-system.rs` handles signed system changes. Desktop modules live under `src/bin/rsp/`.

| Directory | Responsibility |
| --- | --- |
| `apps/<name>/` | Manifest, entry point and app-specific behavior |
| `core/` | Traits, typed commands, shared lists and reports, preferences and metrics |
| `desktop/` | Windows, focus, input routing, snapping, clipboard and drawing |
| `plugins/` | Compiled registry and shared dialogs |

Keep files under 400 lines where practical. Split complex apps into focused Rust modules. The build script discovers manifests and links their factories into the desktop. Review code before building. Apps run with the desktop user's privileges.

## Add a window

Create `apps/diagnostic/app.json`. Choose the next consecutive slot. Existing slots identify saved positions and shortcuts. The current layout reserves 29 slots for apps and three for widgets.

```json
{
  "slot": 12,
  "title": "common.diagnostics",
  "keywords": "doctor diagnostic",
  "color": [148, 226, 213],
  "sign": "+",
  "icon": ["╭──────╮", "│  +   │", "╰──────╯"],
  "multiple": false
}
```

Create `apps/diagnostic/mod.rs`.

```rust
use crate::core::{commands::CommandWindow, operations::Operation};

pub fn launch() -> crate::plugins::Launch {
    Ok(CommandWindow::shortcut(&Operation::Doctor))
}
```

`CommandWindow` handles selection, confirmation, background work and report navigation. Closing the window may leave a running command active. See `apps/maintenance` for a menu. For a searchable list with actions, implement `core::manager::Model` and return `manager::launch::<MyModel>()`. Mask secret inputs explicitly. See Accounts, Services and Alerts.

## Interactive apps

- Implement `Program::label` and `UiApplication` in your view. Return `Ok(Box::new(MyView::default()))` from `launch`.
- Return outer dimensions including the border. Override `preferred` for width-dependent content. The desktop sizes windows at launch and on explicit request. Provide scrolling when content grows.
- Draw within the supplied rectangle. Reuse `Status`, `ListState` and `Report`. The desktop handles window gestures and global shortcuts. Implement local `key`, `mouse` and `paste` as needed. Return true from `editing` while typing so Q reaches the input.
- Opt into `context_menu()` for right-clicks in your content. Emit `Request::Edit(path)` or `Request::Copy(String)` once via `take_request()`. The desktop handles editor focus and the clipboard.
- Use `pending` and nonblocking `poll` for async work. Request `Update::Redraw` when data changes.
- Return shared dialogs through `take_popup`. Use `Popup::warning`, `Popup::error` or `Popup::confirm`. Wait for `answer(true)` before committing a confirmed action.
- Keep English and French JSON keys in sync under `lib/i18n/`. Call `crate::core::preferences::tr("my.key")` for UI text. Add another JSON file with `language.name` and rebuild to register a language. Missing strings fall back to French.
- Share fixed `Operation` verbs through `CliApplication`. Preserve SSH restrictions. Validate arguments again in the appropriate privileged helper. A desktop-only update leaves the existing login binary and helpers in place.

## Show progress

Store a `crate::plugins::progress::Progress` in the view. Use `Progress::default()` for work with an unknown duration. While a worker runs, return true from `pending` and request a redraw when `tick()` returns true. Feed measured byte counts to `set(received, total)` and redraw on changes. Use `draw(frame, area)` to render one row. Reset to the default when starting another phase. Keep I/O in the worker.

## Send a notification

Use the app title key from your manifest and a message key present in both dictionaries. The desktop translates the keys when displaying the history. A click focuses the matching app. Keep optional details short and free of credentials, raw errors, paths and webhook URLs.

```rust
use crate::plugins::notifications::{Level, Notification};

Notification::new("app.settings", Level::Success, "common.image_saved").send()?;
```

The same API works in background workers running as the user. Choose Info, Success, Warning or Error. Use `.detail("v1.2.3")` for a public value. Emit once per state transition. History is limited to 100 entries per Linux account. Use a confirmation dialog for actions that need a decision.

## Responsive desktop apps

See [the UI kit](docs/ui.md) for controls, keyboard navigation, adaptive layouts and rendering checks.

Return `Page::Report` from manager actions to expand results below the selected row. Command menus use the same report component. Enter or a second click folds the result, arrow keys and the wheel scroll it. Set `RSP_REDUCE_MOTION=1` before launching the desktop to skip the 160 ms reveal. Standalone shortcuts keep their full window.

Use `Page::Cards` for manager screens with a current state and related actions. Keep stable identifiers separate from translated labels. Show an unknown state when a probe fails. Check both the split view and the compact keyboard and mouse fallback.

Keep filesystem scans, subprocesses and network probes out of drawing and input handlers. Submit independent work through `core::workers::submit` and poll for completion on the desktop thread. Keep the last good view while refreshing, prevent repeated mutations and discard obsolete results. Use elapsed time and indeterminate progress when there is no measurable total. Cancelling a view does not undo a running operation.

## Verify a release

Download all six assets into one directory. Use the signer file from a trusted checkout and adjust its path if necessary. Both commands must succeed.

```sh
ssh-keygen -Y verify -I rosplus -f .github/release-signers -n rosplus-public-v1 -s SHA256SUMS.sig < SHA256SUMS
sha256sum -c SHA256SUMS
```

## Publish a release

Only T1WiLLi can dispatch the workflow and approve the release environment. Update Cargo.toml, Cargo.lock, install-rsp.sh and `changelog/vX.Y.Z.md` in English. After merge, build a clean main checkout with `bash build.sh` under WSL. Verify the image and binary in `dist/vX.Y.Z/`. From PowerShell with OpenSSH and GitHub CLI authenticated as the owner, run `.\release.ps1`. The signing key remains local.

The script signs the update and checksums, uploads a draft and dispatches Release. Review the deployment in Actions. The workflow checks the source commit, signatures, package version, image and checksums before publishing.
