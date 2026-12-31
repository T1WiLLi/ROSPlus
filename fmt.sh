#!/usr/bin/env bash
# Run from PowerShell with "wsl bash fmt.sh" or "wsl bash fmt.sh --check".
set -eu
cd "$(dirname "$0")"
if [ -f "$HOME/.cargo/env" ]; then
    source "$HOME/.cargo/env"
fi
case "${1:-}" in
    ""|--check) ;;
    *) echo "Usage: bash fmt.sh [--check]" >&2; exit 2 ;;
esac
cargo fmt --all -- "$@"
# Cargo cannot traverse app modules discovered by build.rs through include!().
rustfmt --edition 2021 "$@" src/bin/rsp/apps/*/mod.rs
