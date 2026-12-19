import AppKit
import SwiftUI

private let mint = Color(red: 0.47, green: 0.97, blue: 0.69)
private let muted = Color(red: 0.65, green: 0.71, blue: 0.71)
private let ink = Color(red: 0.046, green: 0.069, blue: 0.075)
private let surface = Color(red: 0.074, green: 0.105, blue: 0.11)

struct Observed: Decodable, Identifiable, Equatable {
  let pid: Int
  let name: String
  let files: Int?
  let sockets: Int?
  var id: Int { pid }
}
struct Event: Identifiable {
  let id = UUID()
  let time = Date()
  let message: String
}

enum Pane: String, CaseIterable {
  case overview = "本机概览"
  case launch = "受限启动"
  case audit = "活动记录"
  case checks = "防护自检"
  var symbol: String {
    switch self {
    case .overview: return "rectangle.grid.2x2"
    case .launch: return "terminal"
    case .audit: return "clock.arrow.circlepath"
    case .checks: return "checkmark.shield"
    }
  }
}

#if GUARD_TESTS
private let engine = URL(fileURLWithPath: CommandLine.arguments[1])
#else
private let engine = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/aos")
#endif

enum Power: String {
  case off = "已关闭"
  case checking = "正在自检"
  case ready = "已启动"
  case closing = "正在关闭"
  case failed = "自检失败"

  var action: String {
    switch self {
    case .off: return "一键启动"
    case .checking, .ready: return "一键关闭"
    case .closing: return "正在关闭…"
    case .failed: return "重新启动"
    }
  }
}

// Drain even after reaching the display limit. No child text is parsed as a policy event.
private func collect(_ pipe: Pipe) -> String {
  var data = Data()
  let limit = 65536
  var clipped = false
  while true {
    let chunk = pipe.fileHandleForReading.availableData
    if chunk.isEmpty { break }
    let remaining = limit - data.count
    if chunk.count > remaining { clipped = true }
    data.append(chunk.prefix(remaining))
  }
  return String(decoding: data, as: UTF8.self) + (clipped ? "\n… 显示上限 64 KiB" : "")
}

private func invoke(_ args: [String], process: Process = Process()) throws -> (Int32, String) {
  let pipe = Pipe()
  process.executableURL = engine
  process.arguments = args
  process.standardInput = FileHandle.nullDevice
  process.standardOutput = pipe
  process.standardError = pipe
  process.environment = ["HOME": NSHomeDirectory(), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"]
  try process.run()
  let text = collect(pipe)
  process.waitUntilExit()
  return (process.terminationStatus, text)
}

@MainActor final class Model: ObservableObject {
  static let shared = Model()
  @Published var pane = Pane.overview
  @Published var rows = [Observed]()
  @Published var events = [Event]()
  @Published var status = "等待检查"
  @Published var selection = "claude"
  @Published var folder = ""
  @Published var arguments = "--version"
  @Published var port = ""
  @Published var console = ""
  @Published var checks = ""
  @Published private(set) var power = Power.off
  var passed: Bool { power == .ready }
  var monitoring: Bool { passed && !paused }
  private var testing = false
  @Published var running = false
  @Published var stopping = false
  @Published private(set) var paused = false
  private var scanning = false
  private var session: Process?

  fileprivate func showPreview() {
    power = .ready
    status = "预览样例"
  }
  func log(_ message: String) {
    events.insert(Event(message: message), at: 0)
    if events.count > 200 { events.removeLast() }
  }
  func scan() {
    guard monitoring && !scanning else { return }
    scanning = true
    Task {
      defer {
        scanning = false
        finishShutdown()
      }
      let next: [Observed]? = await Task.detached {
        guard let (code, text) = try? invoke(["inventory"]), code == 0 else { return nil }
        return try? JSONDecoder().decode([Observed].self, from: Data(text.utf8))
      }.value
      guard monitoring else { return }
      guard let next else {
        status = "扫描失败"
        rows = []
        return
      }
      for row in next where !rows.contains(where: { $0.pid == row.pid && $0.name == row.name }) {
        log("观察到进程  ·  \(row.name)  #\(row.pid)")
      }
      for old in rows where !next.contains(where: { $0.pid == old.pid && $0.name == old.name }) {
        log("进程离开列表  ·  \(old.name)  #\(old.pid)")
      }
      rows = next
      status = "更新于 " + Date().formatted(date: .omitted, time: .standard)
    }
  }
  func togglePower() {
    switch power {
    case .off, .failed: check()
    case .checking, .ready: shutdown()
    case .closing: break
    }
  }
  func toggleScan() {
    guard passed else { return }
    paused.toggle()
    if monitoring { scan() }
  }
  func shutdown() {
    guard power != .closing && power != .off else { return }
    power = .closing
    rows = []
    status = "等待检查"
    paused = false
    stop()
    finishShutdown()
  }
  private func finishShutdown() {
    // Revoke launch permission immediately, but report off only after all helpers drain.
    guard power == .closing && !running && !scanning && !testing else { return }
    power = .off
    log("已关闭扫描和受限启动")
  }
  func check() {
    guard !testing && !running && power != .closing else { return }
    testing = true
    power = .checking
    paused = false
    rows = []
    status = "等待检查"
    checks = "正在本地验证文件与网络边界…"
    Task {
      let result = await Task.detached { try? invoke(["doctor"]) }.value
      testing = false
      guard power == .checking else {
        checks = "已关闭，本次检查结果已丢弃。"
        finishShutdown()
        return
      }
      checks = result?.1 ?? "无法启动 AOS"
      power = result?.0 == 0 ? .ready : .failed
      log(passed ? "自检通过，已启动扫描和受限启动" : "自检失败，已停用受限启动")
      if passed { scan() }
    }
  }
  var valid: Bool {
    !selection.isEmpty && !folder.isEmpty && (port.isEmpty || (UInt16(port) ?? 0) >= 1024)
  }
  func start() {
    guard valid && passed && !running else { return }
    var args = ["run", selection, "--workspace", folder]
    if !port.isEmpty { args += ["--local-port", port] }
    args += ["--"] + arguments.split(separator: "\n").map(String.init)
    let child = Process()
    session = child
    running = true
    stopping = false
    console = "正在启动…"
    log(port.isEmpty ? "请求启动  ·  只读，断网" : "请求启动  ·  只读，本机端口 \(port)")
    let request = args
    Task {
      let result = await Task.detached { try? invoke(request, process: child) }.value
      console = result?.1 ?? "无法启动 AOS"
      let code = result?.0 ?? -1
      log("会话结束  ·  退出码 \(code)")
      session = nil
      running = false
      stopping = false
      finishShutdown()
      scan()
    }
  }
  func stop() {
    guard let child = session else { return }
    stopping = true
    if child.isRunning {
      child.terminate()
    } else {
      Task {
        try? await Task.sleep(nanoseconds: 100_000_000)
        if session === child { stop() }
      }
    }
  }
}

struct Action: ButtonStyle {
  var primary = false
  @Environment(\.isEnabled) var enabled
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.font(.system(size: 13, weight: .semibold))
      .padding(.horizontal, 15).frame(height: 35)
      .foregroundStyle(primary ? ink : Color.white)
      .background(primary ? mint : Color.white.opacity(0.09), in: RoundedRectangle(cornerRadius: 7))
      .opacity(!enabled ? 0.35 : configuration.isPressed ? 0.65 : 1)
  }
}

struct Dashboard: View {
  @ObservedObject var model: Model
  @State private var confirm = false
  var body: some View {
    HStack(spacing: 0) {
      VStack(alignment: .leading, spacing: 8) {
        HStack(spacing: 8) {
          Image(systemName: "shield.lefthalf.filled").foregroundStyle(mint)
          Text("AOS Guard").fontWeight(.bold)
        }.font(.system(size: 21)).padding(.bottom, 36).padding(.leading, 10)
        ForEach(Pane.allCases, id: \.self) { page in
          Button {
            model.pane = page
          } label: {
            HStack(spacing: 12) {
              Image(systemName: page.symbol).frame(width: 20)
              Text(page.rawValue).fontWeight(.medium)
              Spacer()
              if page == .launch && model.running { Circle().fill(mint).frame(width: 7) }
            }.padding(.horizontal, 12).frame(height: 40)
              .background(
                model.pane == page ? mint.opacity(0.10) : Color.clear,
                in: RoundedRectangle(cornerRadius: 7)
              )
              .contentShape(Rectangle())
          }.buttonStyle(.plain).foregroundStyle(model.pane == page ? mint : muted)
        }
        Spacer()
        Button {
          NSApp.terminate(nil)
        } label: {
          Label("退出 AOS Guard", systemImage: "rectangle.portrait.and.arrow.right")
            .padding(10).contentShape(Rectangle())
        }.buttonStyle(.plain).foregroundStyle(muted).help("停止本次会话并退出应用 ⌘Q")
        Text("macOS   /   PREVIEW").font(.system(size: 11, design: .monospaced)).foregroundStyle(
          muted
        ).padding(10)
      }.padding(.horizontal, 16).padding(.vertical, 28).frame(width: 200).background(surface)
      VStack(alignment: .leading, spacing: 22) {
        HStack {
          Text(model.pane.rawValue).font(.system(size: 27, weight: .bold))
          Spacer()
          if model.running {
            Button(model.stopping ? "正在停止" : "仅停止会话") { model.stop() }.buttonStyle(Action())
              .disabled(model.stopping)
          }
          if model.power != .closing {
            HStack(spacing: 6) {
              Circle().fill(model.passed ? mint : model.power == .off ? muted : Color.orange)
                .frame(width: 7, height: 7)
              Text(model.power.rawValue).foregroundStyle(muted)
            }
          }
          Button { model.togglePower() } label: {
            Label(model.power.action, systemImage: "power")
          }.buttonStyle(Action(primary: true)).disabled(model.power == .closing)
            .help(model.passed ? "停止扫描和本次受限会话，保留窗口" : "启动时自动检查文件和网络限制")
        }
        switch model.pane {
        case .overview: overview
        case .launch: launcher
        case .audit: history
        case .checks: verification
        }
        Spacer(minLength: 0)
      }.padding(32).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }.background(ink).foregroundStyle(Color.white).preferredColorScheme(.dark).tint(mint)
      .frame(minWidth: 890, minHeight: 625)
      .task(id: model.monitoring) {
        guard model.monitoring else { return }
        while !Task.isCancelled {
          do { try await Task.sleep(nanoseconds: 6_000_000_000) } catch { return }
          if !Task.isCancelled { model.scan() }
        }
      }
      .onReceive(model.$power) { state in
        if state != .ready { confirm = false }
      }
      .alert("启动只读会话？", isPresented: $confirm) {
        Button("取消", role: .cancel) {}
        Button("确认启动") { model.start() }
      } message: {
        Text(
          "\(model.selection)\n\(model.folder)\n程序可读取项目中的普通文件。\(model.port.isEmpty ? "网络关闭。" : "本机端口 " + model.port + " 可转发数据，请确认服务可信。")"
        )
      }
  }

  var overviewHint: String {
    switch model.power {
    case .off: return "点击「一键启动」自动自检并开始观察。已打开的应用不会被隔离。"
    case .checking: return "正在检查本机文件与网络限制。通过后开始观察，不会自动运行命令。"
    case .ready: return "其他应用仅供观察。「一键关闭」会停止扫描和当前受限会话。"
    case .closing: return "正在等待本次任务结束。其他应用不受影响。"
    case .failed: return "未启动扫描和受限会话。请查看自检结果。"
    }
  }
  var overview: some View {
    VStack(alignment: .leading, spacing: 16) {
      HStack(alignment: .center, spacing: 20) {
        Image(systemName: "eye").font(.system(size: 35)).foregroundStyle(.orange)
        VStack(alignment: .leading, spacing: 7) {
          Text("仅限制经 Guard 启动的命令").font(.system(size: 18, weight: .semibold))
          Text(overviewHint).foregroundStyle(muted).fixedSize(horizontal: false, vertical: true)
        }
        Spacer()
        if model.power == .failed {
          Button("查看自检") { model.pane = .checks }.buttonStyle(Action())
        } else if model.passed {
          Button(model.running ? "查看会话" : "受限启动") { model.pane = .launch }.buttonStyle(Action())
        }
      }.padding(20).background(surface, in: RoundedRectangle(cornerRadius: 12))
      HStack {
        Text("匹配的进程  ·  \(model.rows.count)").font(.headline)
        Spacer()
        if model.passed {
          Text(model.paused ? "已暂停，显示上次结果" : model.status).foregroundStyle(muted).font(.caption)
          Button(model.paused ? "恢复扫描" : "暂停扫描") {
            model.toggleScan()
          }.buttonStyle(Action())
        }
      }.padding(.top, 10)
      row("应用名称", "进程号", "普通文件", "网络套接字", "识别方式").foregroundStyle(muted)
      Divider()
      if model.rows.count <= 3 {
        processRows
        Spacer()
      } else {
        ScrollView { processRows }
      }
      Text("每 6 秒采样一次。数字是可见描述符计数，不能证明文件已上传。短时访问、脚本和改名进程可能漏报。").foregroundStyle(muted).font(.callout)
        .fixedSize(horizontal: false, vertical: true)
    }
  }
  @ViewBuilder var processRows: some View {
    if model.rows.isEmpty {
      Text(model.passed ? (model.status == "扫描失败" ? "扫描失败" : "当前没有匹配的进程") : "未在扫描")
        .foregroundStyle(muted).padding(30)
    }
    ForEach(model.rows) { item in
      row(
        item.name, String(item.pid), item.files.map(String.init) ?? "—",
        item.sockets.map(String.init) ?? "—", "名称匹配"
      ).padding(.vertical, 8)
      Divider()
    }
  }
  func row(_ a: String, _ b: String, _ c: String, _ d: String, _ e: String) -> some View {
    HStack {
      Text(a).fontWeight(.medium).frame(maxWidth: .infinity, alignment: .leading)
      Text(b).frame(width: 90)
      Text(c).frame(width: 105)
      Text(d).frame(width: 108)
      Text(e).frame(width: 100)
    }.monospacedDigit()
  }
  func choose(folder: Bool) {
    let dialog = NSOpenPanel()
    dialog.canChooseDirectories = folder
    dialog.canChooseFiles = !folder
    dialog.allowsMultipleSelection = false
    if dialog.runModal() == .OK, let url = dialog.url {
      if folder { model.folder = url.path } else { model.selection = url.path }
    }
  }
  var launcher: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("只读项目  /  临时 HOME  /  最长 60 分钟").font(.headline).foregroundStyle(mint)
      Text("仅运行非交互命令。请选择专用项目目录，先移除私密文件。隐藏路径和部分密钥文件会被额外限制。").foregroundStyle(muted).fixedSize(
        horizontal: false, vertical: true)
      Group {
        HStack {
          TextField("程序名或绝对路径", text: $model.selection)
          Button("选择程序") { choose(folder: false) }
        }
        HStack {
          TextField("项目目录", text: $model.folder)
          Button("选择目录") { choose(folder: true) }
        }
        Text("参数 · 每行一个，不要填入凭据").foregroundStyle(muted)
        TextEditor(text: $model.arguments).font(.system(.body, design: .monospaced)).frame(
          height: 54)
        HStack {
          Text("本机 TCP 端口")
          TextField("留空即断网", text: $model.port).frame(width: 135)
          Spacer()
          if !model.passed {
            Text("先在右上角启动 Guard").foregroundStyle(muted)
          }
          Button("检查并启动") { confirm = true }.disabled(!model.passed || !model.valid).buttonStyle(
            Action(primary: true))
        }
      }.disabled(model.running)
      Divider()
      Text("命令输出  ·  结束后显示，不写入活动记录").foregroundStyle(muted)
      terminal(model.console)
    }
  }
  var verification: some View {
    VStack(alignment: .leading, spacing: 20) {
      Text("仅使用临时文件和本机 TCP 监听器。检查只对 AOS 启动的进程有效。").foregroundStyle(muted)
      Button(model.passed ? "重新自检" : "启动并自检") { model.check() }.buttonStyle(Action())
        .disabled(model.running || model.power == .checking || model.power == .closing)
      terminal(model.checks)
    }
  }
  func terminal(_ text: String) -> some View {
    ScrollView {
      Text(text).font(.system(size: 13, design: .monospaced)).lineSpacing(5).textSelection(.enabled)
        .frame(maxWidth: .infinity, alignment: .leading).padding(16)
    }.frame(maxWidth: .infinity, maxHeight: .infinity).background(
      surface, in: RoundedRectangle(cornerRadius: 9))
  }
  var history: some View {
    VStack(alignment: .leading) {
      HStack {
        Text("仅保留本次打开期间最近 200 条状态变化").foregroundStyle(muted)
        Spacer()
        Button("清空") { model.events.removeAll() }.buttonStyle(Action())
      }
      ScrollView {
        ForEach(model.events) { event in
          HStack {
            Text(event.time, style: .time).foregroundStyle(muted).frame(
              width: 90, alignment: .leading)
            Text(event.message)
            Spacer()
          }.padding(.vertical, 10)
          Divider()
        }
      }
    }
  }
}

@MainActor final class Delegate: NSObject, NSApplicationDelegate {
  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    Model.shared.shutdown()
    if Model.shared.power == .off { return .terminateNow }
    Task {
      while Model.shared.power != .off { try? await Task.sleep(nanoseconds: 100_000_000) }
      sender.reply(toApplicationShouldTerminate: true)
    }
    return .terminateLater
  }
}

struct GuardMenu: View {
  @ObservedObject var model: Model
  @Environment(\.openWindow) private var openWindow
  var body: some View {
    Text("AOS Guard · " + model.power.rawValue)
    Button(model.power.action) { model.togglePower() }.disabled(model.power == .closing)
    if model.running {
      Button("仅停止会话") { model.stop() }.disabled(model.stopping)
    }
    Divider()
    Button("显示主窗口") {
      openWindow(id: "main")
      NSApp.activate(ignoringOtherApps: true)
    }
    Button("退出 AOS Guard") { NSApp.terminate(nil) }
  }
}

#if !GUARD_TESTS
@main struct GuardApp: App {
  @NSApplicationDelegateAdaptor(Delegate.self) var delegate
  init() {
    if CommandLine.arguments.contains("--smoke") {
      guard let result = try? invoke(["doctor"]), result.0 == 0,
        let list = try? invoke(["inventory"]), list.0 == 0,
        (try? JSONDecoder().decode([Observed].self, from: Data(list.1.utf8))) != nil
      else { exit(1) }
      print(result.1)
      exit(0)
    }
    if CommandLine.arguments.contains("--render") {
      let model = Model.shared
      if !CommandLine.arguments.contains("--idle") {
        model.showPreview()
        model.rows = [
          Observed(pid: 101, name: "Claude", files: 22, sockets: 1),
          Observed(pid: 102, name: "Codex", files: 8, sockets: 0),
        ]
      }
      let renderer = ImageRenderer(content: Dashboard(model: model).frame(width: 980, height: 665))
      guard let image = renderer.cgImage,
        let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
      else { exit(1) }
      try! data.write(to: URL(fileURLWithPath: CommandLine.arguments.last!))
      exit(0)
    }
  }
  var body: some Scene {
    Window("AOS Guard", id: "main") {
      Dashboard(model: Model.shared)
    }.defaultSize(width: 980, height: 665)
    MenuBarExtra("AOS Guard", systemImage: "shield.lefthalf.filled") {
      GuardMenu(model: Model.shared)
    }
  }
}
#endif
