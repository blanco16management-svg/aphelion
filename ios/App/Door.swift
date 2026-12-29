import AppIntents

/// The ways into Aphelion from outside: widgets, Control Center, the app icon, Siri and links like aphelion://search.
nonisolated enum Door: String, Sendable {
    case search, tab, hidden = "private", speed, report
    init?(_ u: URL) { guard u.scheme == "aphelion", let d = Door(rawValue: u.host() ?? "") else { return nil }; self = d }
    var url: URL { URL(string: "aphelion://\(rawValue)")! }

    /// What the app does when someone comes in. If it's still starting, they wait.
    @MainActor static var knock: ((Door) -> Void)? { didSet { if let knock, let d = waiting { waiting = nil; knock(d) } } }
    @MainActor private static var waiting: Door?
    @MainActor static func open(_ d: Door) { if let knock { knock(d) } else { waiting = d } }
}

nonisolated struct SearchIntent: AppIntent {
    static let title: LocalizedStringResource = "Search"
    static let description = IntentDescription("Opens Aphelion, ready to type.")
    static let supportedModes: IntentModes = .foreground
    func perform() async throws -> some IntentResult { await Door.open(.search); return .result() }
}
nonisolated struct TabIntent: AppIntent {
    static let title: LocalizedStringResource = "New tab"
    static let description = IntentDescription("Opens a new tab in Aphelion.")
    static let supportedModes: IntentModes = .foreground
    func perform() async throws -> some IntentResult { await Door.open(.tab); return .result() }
}
nonisolated struct PrivateIntent: AppIntent {
    static let title: LocalizedStringResource = "New private tab"
    static let description = IntentDescription("Opens a new private tab in Aphelion.")
    static let supportedModes: IntentModes = .foreground
    func perform() async throws -> some IntentResult { await Door.open(.hidden); return .result() }
}
nonisolated struct SpeedIntent: AppIntent {
    static let title: LocalizedStringResource = "Speed test"
    static let description = IntentDescription("Opens Aphelion and tests how fast your internet is.")
    static let supportedModes: IntentModes = .foreground
    func perform() async throws -> some IntentResult { await Door.open(.speed); return .result() }
}
