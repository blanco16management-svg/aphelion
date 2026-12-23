import LocalAuthentication
import SwiftUI

/// Keeps private tabs closed until it's you. They open when you show who you are, and close again as soon as you leave them.
@Observable final class Lock {
    private(set) var open = false
    private(set) var asking = false
    /// iOS asks by itself once each time. After a no, you press the button.
    @ObservationIgnored private var asked = false
    /// What has to wait until it's you, like a page that should load in a private tab.
    @ObservationIgnored private var waiting: [() -> Void] = []
    static let name: String = { let c = LAContext(); _ = c.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil); return switch c.biometryType { case .faceID: "Face ID"; case .touchID: "Touch ID"; default: "your passcode" } }()
    static var possible: Bool { LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) }

    func close() { open = false; asked = false; waiting = [] }
    /// You were just asked somewhere else, so there is no need to ask again.
    func passed() { asked = true; let w = waiting; waiting = []; withAnimation(Motion.move) { open = true }; w.forEach { $0() } }
    func then(_ f: @escaping () -> Void) { waiting.append(f) }
    func ask(byItself: Bool = false) async {
        guard !open, !asking, !(byItself && asked) else { return }
        asked = true; asking = true; defer { asking = false }
        if await Self.ask("Open your private tabs") { Feel.done(); passed() } else { Feel.no() }
    }
    /// iOS is asking right now, anywhere in the app.
    private(set) static var busy = false
    static func ask(_ why: String) async -> Bool { busy = true; defer { busy = false }; return (try? await LAContext().evaluatePolicy(.deviceOwnerAuthentication, localizedReason: why)) ?? false }
}
