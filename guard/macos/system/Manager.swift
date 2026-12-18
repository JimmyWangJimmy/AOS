import NetworkExtension
// Separate administrative host. This target is never embedded in the local preview.
// No configuration changes until an administrator presses one of the buttons.
import SwiftUI
import SystemExtensions

final class Requests: NSObject, ObservableObject, OSSystemExtensionRequestDelegate {
  static let files = "io.github.jimmywangjimmy.AOSGuard.Files"
  static let network = "io.github.jimmywangjimmy.AOSGuard.Network"
  @Published var message = "No changes requested"
  @Published var busy = false
  private var pending: OSSystemExtensionRequest?

  func request(_ id: String, install: Bool) {
    guard !busy else { return }
    busy = true
    let request =
      install
      ? OSSystemExtensionRequest.activationRequest(forExtensionWithIdentifier: id, queue: .main)
      : OSSystemExtensionRequest.deactivationRequest(forExtensionWithIdentifier: id, queue: .main)
    message = "Waiting for macOS"
    pending = request
    request.delegate = self
    OSSystemExtensionManager.shared.submitRequest(request)
  }

  func requestNeedsUserApproval(_ request: OSSystemExtensionRequest) {
    message = "Review the macOS System Settings request"
  }
  func request(
    _ request: OSSystemExtensionRequest,
    actionForReplacingExtension old: OSSystemExtensionProperties,
    withExtension new: OSSystemExtensionProperties
  ) -> OSSystemExtensionRequest.ReplacementAction {
    // Require a separate removal decision for a replacement.
    return .cancel
  }
  func request(
    _ request: OSSystemExtensionRequest, didFinishWithResult result: OSSystemExtensionRequest.Result
  ) {
    pending = nil
    busy = false
    message =
      result == .completed
      ? "macOS completed the request. Verify with the fixture." : "macOS requires a restart"
  }
  func request(_ request: OSSystemExtensionRequest, didFailWithError error: Error) {
    pending = nil
    busy = false
    message = error.localizedDescription
  }

  func filter(enabled: Bool) {
    guard !busy else { return }
    busy = true
    let manager = NEFilterManager.shared()
    manager.loadFromPreferences { error in
      if let error {
        self.message = error.localizedDescription
        self.busy = false
        return
      }
      if let existing = manager.providerConfiguration,
        existing.filterDataProviderBundleIdentifier != Self.network
      {
        self.message = "A different filter is configured. No change made."
        self.busy = false
        return
      }
      if !enabled && manager.providerConfiguration == nil {
        self.message = "No AOS filter configured"
        self.busy = false
        return
      }
      let config = NEFilterProviderConfiguration()
      config.filterSockets = true
      config.filterDataProviderBundleIdentifier = Self.network
      manager.providerConfiguration = config
      manager.localizedDescription = "AOS Guard • pilot quarantine"
      manager.isEnabled = enabled
      manager.saveToPreferences { error in
        self.message =
          error?.localizedDescription ?? "Preference saved. Check actual traffic in the pilot."
        self.busy = false
      }
    }
  }
}

@main struct Pilot: App {
  @StateObject private var requests = Requests()
  private let target =
    Bundle.main.object(forInfoDictionaryKey: "AOSTarget") as? String ?? "Unconfigured"
  var body: some Scene {
    Window("AOS Guard • Pilot administration", id: "main") {
      VStack(alignment: .leading, spacing: 18) {
        Text("Target executable  ·  " + target).font(.title2)
        Text(
          "Lab build. File rules deny sensitive opens. Quarantine blocks new outbound flows, including model calls, for the selected executable. Verify in an isolated test account."
        )
        HStack {
          Button("Request file extension") { requests.request(Requests.files, install: true) }
          Button("Remove file extension") { requests.request(Requests.files, install: false) }
        }
        HStack {
          Button("Request network extension") { requests.request(Requests.network, install: true) }
          Button("Remove network extension") { requests.request(Requests.network, install: false) }
        }
        HStack {
          Button("Enable quarantine") { requests.filter(enabled: true) }
          Button("Disable quarantine") { requests.filter(enabled: false) }
        }
        Text("Disable quarantine before removing the network extension.").foregroundStyle(
          .secondary)
        Divider()
        Text(requests.message).textSelection(.enabled)
      }.disabled(requests.busy).padding(28).frame(width: 590)
    }
  }
}
