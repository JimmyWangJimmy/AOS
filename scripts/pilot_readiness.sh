#!/usr/bin/env bash
# Non-mutating prerequisite check. Never enumerate private keys or dump profiles.
set -euo pipefail
cd "$(dirname "$0")/.."
app="${1:-dist/pilot/AOS Pilot.app}"
[[ -d "$app" ]] || { echo 'Missing pilot bundle. Run scripts/build_pilot.sh first.'; exit 1; }
missing=0
if ! security find-identity -v -p codesigning | grep 'Developer ID Application:' >/dev/null; then
  echo 'Missing valid Developer ID Application signing identity.'
  missing=1
fi
for bundle in "$app" "$app"/Contents/Library/SystemExtensions/*.systemextension; do
  test -d "$bundle" || { echo 'Missing system extensions'; exit 1; }
  plutil -lint "$bundle/Contents/Info.plist" >/dev/null
  if [[ ! -f "$bundle/Contents/embedded.provisionprofile" ]]; then
    echo "Missing profile for $(basename "$bundle")"
    missing=1
  fi
  if ! codesign --verify --strict -R 'anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists' "$bundle" 2>/dev/null; then
    echo "Missing trusted Developer ID signature for $(basename "$bundle")"
    missing=1
  fi
done
echo 'Preflight only. Check entitlements, notarization and OS consent separately.'
exit "$missing"
