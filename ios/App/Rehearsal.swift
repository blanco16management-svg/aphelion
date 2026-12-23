#if DEBUG
import SwiftUI

/// Puts the app in a certain state for pictures and checks, like: -aphelion.fresh YES -aphelion.show tabs. Not in the released app.
enum Rehearsal {
    static func prepare() {
        let d = UserDefaults.standard
        if d.bool(forKey: "aphelion.fresh") {
            for k in ["engine", "shield", "lock", "greeting", "introduced", "open", "favorites", "blocked"] { d.removeObject(forKey: k) }
            try? FileManager.default.removeItem(at: URL.applicationSupportDirectory.appending(path: "Aphelion/tabs.json")); try? FileManager.default.removeItem(at: URL.applicationSupportDirectory.appending(path: "Aphelion/history.json"))
        }
        if d.bool(forKey: "aphelion.skip") { d.set(true, forKey: "introduced") }
    }
    /// With -aphelion.pace YES it writes down every picture that came late, and when that was.
    private static let pacing = UserDefaults.standard.bool(forKey: "aphelion.pace"), began = CACurrentMediaTime()
    private static var frames = 0, second = 0
    static func frame(_ dt: Double) {
        guard pacing else { return }; let t = CACurrentMediaTime() - began; frames += 1
        if dt > 0.024 { NSLog("HB late %.0f ms at %.2f s", dt * 1000, t) }
        if Int(t) != second { NSLog("HB %d pictures in second %d", frames, second); second = Int(t); frames = 0 }
    }
    static func play(_ b: Browser) {
        let d = UserDefaults.standard, s = Frame.stage
        Task {
            try? await Task.sleep(for: .seconds(0.6))
            for u in (d.string(forKey: "aphelion.open") ?? "").split(separator: " ") { b.newTab(url: Address.site(String(u))!); try? await Task.sleep(for: .seconds(d.double(forKey: "aphelion.wait") + 0.1)) }
            for w in (d.string(forKey: "aphelion.show") ?? "").split(separator: " ") {
                switch w {
                case "tabs": s.open(b)
                case "back": s.close(b)
                case "menu", "history", "downloads", "settings": b.panel = Panel(rawValue: String(w))
                case "private": b.newTab(private: true)
                case "type": withAnimation(Motion.move) { b.typing = true }
                case "small": b.current.small = true
                case "pull": s.prepare(b); withAnimation(Motion.move) { s.pull = CGSize(width: 20, height: -260) }
                case "slide": withAnimation(Motion.move) { s.slide = -170 }
                case "wait": try? await Task.sleep(for: .seconds(1.5))
                case let x where x.hasPrefix("intro"): s.galaxy.speed = 2.9; withAnimation(Motion.move) { s.intro = Int(x.dropFirst(5)) }
                case let x where x.hasPrefix("hold"): let y = (Double(x.dropFirst(4)) ?? 1) * Tab.need, t = b.current; for i in 1...30 { t.pull(y * Double(i) / 30, true); try? await Task.sleep(for: .milliseconds(16)) }
                case "let": b.current.web?.scrollView.setContentOffset(.zero, animated: true); b.current.pull(Tab.need, false)
                case let x where x.hasPrefix("load"): b.current.loading = true; b.current.progress = Double(x.dropFirst(4)) ?? 0.5
                case let x where x.hasPrefix("group:"): b.addGroup(String(x.dropFirst(6)), with: b.current)
                case let x where x.hasPrefix("in:"): b.enter(b.groups.first { $0.name == x.dropFirst(3) }?.id)
                case let x where x.hasPrefix("find:"): s.search = String(x.dropFirst(5))
                case let x where x.hasPrefix("go:"): b.go(String(x.dropFirst(3)))
                case let x where x.hasPrefix("scroll"): b.current.web?.scrollView.setContentOffset(CGPoint(x: 0, y: Int(x.dropFirst(6)) ?? 0), animated: true)
                default: break
                }
                try? await Task.sleep(for: .seconds(0.7))
            }
        }
    }
}
#endif
