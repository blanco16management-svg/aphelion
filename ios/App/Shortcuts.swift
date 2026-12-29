import AppIntents

/// What Siri, Spotlight and the Shortcuts app know about Aphelion.
nonisolated struct Shortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: SearchIntent(), phrases: ["Search in \(.applicationName)", "Search with \(.applicationName)"], shortTitle: "Search", systemImageName: "magnifyingglass")
        AppShortcut(intent: TabIntent(), phrases: ["New tab in \(.applicationName)", "Open a tab in \(.applicationName)"], shortTitle: "New tab", systemImageName: "plus")
        AppShortcut(intent: PrivateIntent(), phrases: ["New private tab in \(.applicationName)", "Open a private tab in \(.applicationName)"], shortTitle: "New private tab", systemImageName: "lock")
        AppShortcut(intent: SpeedIntent(), phrases: ["Speed test in \(.applicationName)", "Test my internet with \(.applicationName)"], shortTitle: "Speed test", systemImageName: "gauge.with.dots.needle.67percent")
    }
}
