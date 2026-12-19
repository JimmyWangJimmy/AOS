import Foundation

// Use the same model and bundled Rust helper as the window and menu bar.
@main @MainActor struct PowerTests {
  static func waitFor(_ condition: () -> Bool) async throws {
    for _ in 0..<500 {
      if condition() { return }
      try await Task.sleep(nanoseconds: 20_000_000)
    }
    fatalError("Timed out waiting for a Guard transition")
  }

  static func main() async throws {
    let m = Model()
    let fm = FileManager.default
    let dir = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try fm.createDirectory(at: dir, withIntermediateDirectories: false)
    defer { try? fm.removeItem(at: dir) }
    m.folder = dir.path
    m.selection = "/bin/sleep"
    m.arguments = "30"
    precondition(!m.monitoring && m.power == .off)
    m.start()
    precondition(!m.running)
    if CommandLine.arguments.contains("--failure") {
      m.togglePower()
      try await waitFor { m.power == .failed }
      m.start()
      precondition(!m.running && !m.monitoring)
      m.shutdown()
      precondition(m.power == .off)
      print("Failed self-check leaves monitoring and launches disabled")
      return
    }
    m.togglePower()
    precondition(m.power == .checking && !m.monitoring)
    m.togglePower()
    m.togglePower()
    precondition(m.power == .closing)
    try await waitFor { m.power == .off }
    precondition(!m.passed && m.rows.isEmpty)

    m.togglePower()
    try await waitFor { m.power == .ready }
    precondition(m.monitoring && !m.running)
    m.toggleScan()
    precondition(!m.monitoring && m.passed)
    m.toggleScan()
    precondition(m.monitoring)
    m.start()
    try await Task.sleep(nanoseconds: 500_000_000)
    precondition(m.running)
    m.togglePower()
    precondition(!m.monitoring && !m.passed && m.power == .closing)
    try await waitFor { m.power == .off }
    precondition(!m.running && !m.stopping && m.rows.isEmpty)
    m.start()
    precondition(!m.running)
    m.togglePower()
    try await waitFor { m.power == .ready }
    precondition(!m.running && m.monitoring)
    m.start()
    m.shutdown()
    try await waitFor { m.power == .off }
    precondition(!m.running && !m.monitoring)
    print("Power controls: startup, cancellation, pause, session teardown, restart and quit passed")
  }
}
