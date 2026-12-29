import SwiftUI
import WebKit

/// What the app needs for the first time takes longest. So the panels and all tabs are built once in a quiet moment, where you can't see it, and after that they open at once.
enum Warm {
    static func up(_ b: Browser, _ s: Stage) async {
        await quiet(b, s); await Skies.shared.prepare(s, false)
        await quiet(b, s); Tab.stock(); browse()
        for v in [AnyView(MenuPanel(browser: b, stage: s)), AnyView(SettingsPanel(browser: b)), AnyView(Overview(browser: b, stage: s)), AnyView(HistoryPanel(browser: b))] {
            await quiet(b, s); await build(v, s)
        }
        await quiet(b, s); await Skies.shared.prepare(s, true)
    }
    /// Nothing moves, and nobody touches anything.
    private static func quiet(_ b: Browser, _ s: Stage) async {
        for _ in 0..<600 {
            try? await Task.sleep(for: .milliseconds(120))
            if s.awake, s.intro == nil, s.opened, !s.overview, !s.drawn, s.slide == 0, !b.typing, !b.current.pulling, !b.current.loading, !b.current.leaving, !b.current.atHome || s.galaxy.resting, b.current.web?.scrollView.isTracking != true, b.current.web?.scrollView.isDecelerating != true { return }
        }
    }
    private static func build(_ v: AnyView, _ s: Stage) async {
        guard let w = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let h = UIHostingController(rootView: v.environment(\.shut) {}.environment(\.follow) { _ in })
        h.view.frame = CGRect(origin: .zero, size: s.size); h.view.isUserInteractionEnabled = false; h.view.accessibilityElementsHidden = true
        w.insertSubview(h.view, at: 0); h.view.layoutIfNeeded()
        try? await Task.sleep(for: .milliseconds(60)); h.view.removeFromSuperview()
    }
    /// WebKit starts its helpers with the first page. An empty one does that now, and WebKit then keeps the next ones ready by itself.
    private static func browse() {
        guard AppDelegate.browser.tabs.allSatisfy({ $0.web == nil }) else { return }
        let w = WKWebView(frame: CGRect(x: 0, y: 0, width: 10, height: 10), configuration: Tab.settings(false)); w.loadHTMLString("<p></p>", baseURL: nil)
        Task { try? await Task.sleep(for: .seconds(4)); w.stopLoading() }
    }
}
