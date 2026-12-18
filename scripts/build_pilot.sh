#!/usr/bin/env bash
# Compile and test only. Never register an extension or modify user preferences.
set -euo pipefail
cd "$(dirname "$0")/.."
base=io.github.jimmywangjimmy.AOSGuard
src=guard/macos/system
out=dist/pilot
target="${AOS_ENROLLED:-AOSGuardFixture}"
[[ "$target" =~ ^[a-zA-Z0-9._-]+$ ]] || { echo "Expected one executable basename" >&2; exit 2; }
mkdir -p "$out"
clang -Wall -Wextra -Werror guard/tests/policy.c -o "$out/policy"
"$out/policy"
app="$out/AOS Pilot.app"
extensions="$app/Contents/Library/SystemExtensions"
mkdir -p "$extensions" "$app/Contents/MacOS"
swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos13.0" -parse-as-library "$src/Manager.swift" -o "$app/Contents/MacOS/Pilot"
for unit in Files Network; do
  folder="$extensions/$base.$unit.systemextension/Contents"
  mkdir -p "$folder/MacOS"
  flags=(-Wall -Wextra -Werror -mmacosx-version-min=13.0 "-DAOS_ENROLLED=\"$target\"")
  if [[ "$unit" == Files ]]; then
    clang "${flags[@]}" -fblocks "$src/FileFilter.c" -lEndpointSecurity -o "$folder/MacOS/$unit"
  else
    clang "${flags[@]}" -fobjc-arc "$src/NetworkFilter.m" -framework NetworkExtension -framework Foundation -o "$folder/MacOS/$unit"
  fi
done
python3 - "$app" "$target" "$base" <<'PY'
import sys, plistlib
from pathlib import Path
app, target, base = sys.argv[1:]
root = Path(app) / "Contents"
for unit in ("Pilot","Files","Network"):
    identifier = base + "." + unit
    host = unit == "Pilot"
    folder = root if host else root / "Library/SystemExtensions" / (identifier+".systemextension") / "Contents"
    info = dict(CFBundleIdentifier=identifier, CFBundleExecutable=unit, CFBundleName="AOS " + unit,
                CFBundleVersion="2", CFBundleShortVersionString="0.2.0",
                LSMinimumSystemVersion="13.0", CFBundlePackageType="APPL" if host else "SYSX",
                NSSystemExtensionUsageDescription="Apply the selected pilot rules to " + target, AOSTarget=target)
    ent = {}
    if host:
        ent["com.apple.developer.system-extension.install"]=True
    if unit=="Files":
        ent["com.apple.developer.endpoint-security.client"]=True
    if unit=="Network":
        info["NetworkExtension"]={"NEProviderClasses":{"com.apple.networkextension.filter-data":"AOSNetworkFilter"}}
    if unit!="Files":
        ent["com.apple.developer.networking.networkextension"]=["content-filter-provider-systemextension"]
    (folder/"Info.plist").write_bytes(plistlib.dumps(info))
    (root.parents[1]/(unit+".entitlements")).write_bytes(plistlib.dumps(ent))
PY
echo "Built unprovisioned pilot targets for $target. No activation attempted."
