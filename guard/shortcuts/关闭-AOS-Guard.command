#!/bin/zsh -f
set -eu
# Ask only the installed Guard app to quit normally. Never launch an absent
# application, send a force-quit, or contact other agents or standalone CLI jobs.
exec /usr/bin/osascript -l JavaScript <<'JXA'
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
        if (!app.terminate && !app.terminated) throw Error('无法退出，请在 Guard 中按 ⌘Q。')
        pending.push(app)
    }
    if (!pending.length) return '未发现正在运行的已安装版 AOS Guard。'
    for (let i = 0; i < 150; i++) {
        if (pending.every(app => app.terminated)) return 'AOS Guard 已退出。'
        delay(0.1)
    }
    throw Error('尚未确认退出，请查看 Guard 窗口。未强制结束任何进程。')
}
JXA
