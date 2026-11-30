#!/usr/bin/env bash
# Runs cargo with the Windows toolchain on a copy of the sources, from WSL.
#
#   scripts/windows.sh                 release build of the app
#   scripts/windows.sh test -p zas   any other cargo command
#
# ZAS_WIN_DIR overrides the Windows folder used for the copy.
set -euo pipefail
cd "$(dirname "$0")/.."

profile=$(cd /mnt/c && powershell.exe -NoProfile -Command 'Write-Output $env:USERPROFILE' | tr -d '\r')
copy=$(wslpath "${ZAS_WIN_DIR:-$profile\\zas-build}")
marker=.zas-build

# The copy is synchronised with deletion, so never take over a folder we did not create.
if [[ -d $copy && ! -e $copy/$marker && -n $(ls -A "$copy") ]]; then
  echo "$copy exists and was not created by this script; set ZAS_WIN_DIR" >&2
  exit 1
fi

bun install --frozen-lockfile
bun run build

mkdir -p "$copy"
touch "$copy/$marker"
rsync -rt --delete --exclude="/$marker" --exclude=/target --exclude=/node_modules \
  --exclude=/.git --exclude=/src-tauri/gen ./ "$copy/"

if (($# == 0)); then
  set -- build --release -p zas --features custom-protocol
fi
cd "$copy"
"$(wslpath "$profile")/.cargo/bin/cargo.exe" "$@"
