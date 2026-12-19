#!/bin/zsh -f
set -eu
# Ask only the installed Guard app to quit normally. Never launch an absent
# application, send a force-quit, or contact other agents or standalone CLI jobs.
pids=$(/usr/bin/osascript -l JavaScript <<'JXA'
ObjC.import('AppKit')
function run() {
    const locations = [ObjC.unwrap($.NSHomeDirectory()) + '/Applications/AOS Guard.app',
                       '/Applications/AOS Guard.app']
    const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(
        'io.github.jimmywangjimmy.AOSGuard')
    const pending = []
    for (let i = 0; i < apps.count; i++) {
        const app = apps.objectAtIndex(i)
        if (!locations.includes(ObjC.unwrap(app.bundleURL.path))) continue
        const pid = app.processIdentifier
        if (!app.terminate) throw Error('无法退出，请在 Guard 中按 ⌘Q。')
        pending.push(pid)
    }
    return pending.join(' ')
}
JXA
)
if [[ -z "$pids" ]]; then
  echo '未发现正在运行的已安装版 AOS Guard。'
  exit 0
fi
# Signal 0 only checks whether the original PID exists. AppKit snapshots can
# remain stale in the script host without a running Cocoa event loop.
for pid in ${=pids}; do
  [[ "$pid" == <-> && "$pid" -gt 1 ]] || exit 1
  for i in {1..150}; do
    kill -0 "$pid" 2>/dev/null || break
    /bin/sleep 0.1
  done
  if kill -0 "$pid" 2>/dev/null; then
    echo '尚未确认退出，请查看 Guard 窗口。未强制结束任何进程。' >&2
    exit 1
  fi
done
echo 'AOS Guard 已退出。'
