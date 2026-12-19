#!/bin/zsh -f
set -eu
for app in "$HOME/Applications/AOS Guard.app" "/Applications/AOS Guard.app"; do
  if [[ -x "$app/Contents/MacOS/AOSGuard" ]]; then
    exec /usr/bin/open "$app"
  fi
done
echo '在「应用程序」中没有找到 AOS Guard。未安装或修改任何程序。' >&2
exit 1
