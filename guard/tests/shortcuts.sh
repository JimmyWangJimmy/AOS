#!/bin/bash
# Only run on a fresh hosted macOS runner, never against an existing installation.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" = true && "${RUNNER_ENVIRONMENT:-}" = github-hosted ]]
app="$HOME/Applications/AOS Guard.app"
[[ ! -e "$app" && ! -e "/Applications/AOS Guard.app" ]]
mkdir -p "$HOME/Applications"
ditto 'dist/AOS Guard.app' "$app"
guard/shortcuts/关闭-AOS-Guard.command
guard/shortcuts/启动-AOS-Guard.command
for i in {1..50}; do
  if pgrep -x AOSGuard >/dev/null; then break; fi
  sleep 0.2
done
pgrep -x AOSGuard
sleep 2
guard/shortcuts/关闭-AOS-Guard.command
if pgrep -x AOSGuard; then exit 1; fi
guard/shortcuts/关闭-AOS-Guard.command
