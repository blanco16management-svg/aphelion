#if DEBUG
import SwiftUI
import Network

/// Puts the app in a certain state for pictures and checks, like: -aphelion.fresh YES -aphelion.show tabs. Not in the released app.
enum Rehearsal {
    static func prepare() {
        let d = UserDefaults.standard
        if d.bool(forKey: "aphelion.fresh") {
            for k in ["engine", "shield", "lock", "greeting", "introduced", "open", "favorites", "blocked", "keep", "tor", "numbers", "countdown", "total", "since", "lists", "lists.looked", "lists.refused", "weekly", "used", "used.last", "rated", "desktop", "sizes", "handle.me", "handle.removed", "handle.blocked"] { d.removeObject(forKey: k) }
            #if HANDLES
            Vault().erase()
            #endif
            try? FileManager.default.removeItem(at: URL.applicationSupportDirectory.appending(path: "Aphelion/tabs.json")); try? FileManager.default.removeItem(at: URL.applicationSupportDirectory.appending(path: "Aphelion/history.json")); try? FileManager.default.removeItem(at: URL.applicationSupportDirectory.appending(path: "Aphelion/speed.json"))
        }
        if d.bool(forKey: "aphelion.skip") { d.set(true, forKey: "introduced"); if !d.bool(forKey: "aphelion.news") { d.set(9, forKey: "news") } }
    }
    /// With -aphelion.pace YES it writes down every picture that came late, and when that was.
    private static let pacing = UserDefaults.standard.bool(forKey: "aphelion.pace"), began = CACurrentMediaTime()
    private static var frames = 0, second = 0
    static func frame(_ dt: Double) {
        guard pacing else { return }; let t = CACurrentMediaTime() - began; frames += 1
        if dt > 0.024 { NSLog("HB late %.0f ms at %.2f s", dt * 1000, t) }
        if Int(t) != second { NSLog("HB %d pictures in second %d", frames, second); second = Int(t); frames = 0 }
    }
    // While a page is pulled: how long the app is busy for every picture, and how far the sky's edge is from the page's.
    private static var busy: [Double] = [], apart: [Double] = [], drawn = 0.0, awoke = 0.0, waited = 0.0, held = false, pictures = 0
    static func sky(_ y: Double) { drawn = y }
    static func picture(_ t: Double) { waited += t; pictures += 1 }
    private static func watch(_ b: Browser) {
        guard pacing else { return }
        let up = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.afterWaiting.rawValue, true, -1_000_000) { _, _ in MainActor.assumeIsolated { awoke = CACurrentMediaTime() } }
        let down = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 3_000_000) { _, _ in MainActor.assumeIsolated {
            let t = b.current, ms = (CACurrentMediaTime() - awoke) * 1000
            if t.pulling { held = true; busy.append(ms); if !t.returning, t.pulled > 0 { apart.append(abs(t.pulled - drawn)) } } else if held {
                held = false; let s = busy.sorted(), a = apart.sorted(); func at(_ v: [Double], _ p: Double) -> Double { v.isEmpty ? 0 : v[min(v.count - 1, Int(Double(v.count) * p))] }
                NSLog("HB pull: %d turns, %d pictures, busy mean %.2f p95 %.2f max %.2f ms, first %.2f ms, blocked %.1f ms in all, apart mean %.2f p95 %.2f max %.2f pt", s.count, pictures, s.reduce(0, +) / Double(max(1, s.count)), at(s, 0.95), s.last ?? 0, busy.prefix(6).max() ?? 0, waited * 1000, a.reduce(0, +) / Double(max(1, a.count)), at(a, 0.95), a.last ?? 0)
                busy = []; apart = []; waited = 0; pictures = 0
            } else { waited = 0; pictures = 0 }
        } }
        CFRunLoopAddObserver(CFRunLoopGetMain(), up, .commonModes); CFRunLoopAddObserver(CFRunLoopGetMain(), down, .commonModes)
    }
    // With -aphelion.pace YES, for every step of -aphelion.show: how long the app is busy between two pictures, and how many pictures came late.
    private static var label: String?, turns: [Double] = [], woke = 0.0, late = 0, ticks = 0, told = 0.0, link: CADisplayLink?
    private final class Beat: NSObject { @objc func beat(_ l: CADisplayLink) { let t = CACurrentMediaTime(); if told > 0, t - told > l.duration * 1.6 { late += Int(((t - told) / l.duration).rounded()) - 1 }; ticks += 1; told = t } }
    private static let beat = Beat()
    private static func gauge() {
        guard pacing, link == nil else { return }
        let l = CADisplayLink(target: beat, selector: #selector(Beat.beat)); l.preferredFrameRateRange = .init(minimum: 60, maximum: 120, preferred: 120); l.add(to: .main, forMode: .common); link = l
        let up = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.afterWaiting.rawValue, true, -2_000_000) { _, _ in MainActor.assumeIsolated { woke = CACurrentMediaTime() } }
        let down = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 4_000_000) { _, _ in MainActor.assumeIsolated { if label != nil, woke > 0 { turns.append((CACurrentMediaTime() - woke) * 1000) } } }
        CFRunLoopAddObserver(CFRunLoopGetMain(), up, .commonModes); CFRunLoopAddObserver(CFRunLoopGetMain(), down, .commonModes)
    }
    private static func next(_ s: String?) {
        guard pacing else { return }; gauge()
        if let label { let v = turns.sorted(); func at(_ p: Double) -> Double { v.isEmpty ? 0 : v[min(v.count - 1, Int(Double(v.count) * p))] }
            NSLog("HB step %@: busy %.0f ms in all, longest %.1f, second %.1f, p95 %.1f, over 8 ms %d times, late pictures %d of %d", label, v.reduce(0, +), v.last ?? 0, v.dropLast().last ?? 0, at(0.95), v.filter { $0 > 8 }.count, late, ticks) }
        label = s; turns = []; late = 0; ticks = 0; told = 0
    }
    /// A handle server on this computer, like -aphelion.handles 127.0.0.1:8933. Without URLSession, which only talks to safe addresses.
    @concurrent static func wire(_ near: String, _ how: String, _ path: String, _ body: Data?, _ key: String?) async -> (Int, Data)? {
        let p = near.split(separator: ":"); guard p.count == 2, let port = NWEndpoint.Port(String(p[1])) else { return nil }
        let c = NWConnection(host: NWEndpoint.Host(String(p[0])), port: port, using: .tcp), b = body ?? Data()
        var head = "\(how) /\(path) HTTP/1.1\r\nHost: 127.0.0.1\r\nDNT: 1\r\nConnection: close\r\n"; if let key { head += "Authorization: Bearer \(key)\r\n" }; if body != nil { head += "Content-Type: application/json\r\nContent-Length: \(b.count)\r\n" }
        c.start(queue: .global()); c.send(content: Data((head + "\r\n").utf8) + b, completion: .contentProcessed { _ in }); defer { c.cancel() }
        var all = Data()
        while true {
            let (d, end) = await withCheckedContinuation { (k: CheckedContinuation<(Data?, Bool), Never>) in c.receive(minimumIncompleteLength: 1, maximumLength: 65536) { d, _, done, e in k.resume(returning: (d, done || e != nil)) } }
            if let d { all += d }; if end { break }
        }
        guard let cut = all.range(of: Data("\r\n\r\n".utf8)), let status = String(data: all[..<cut.lowerBound], encoding: .utf8)?.split(separator: " ").dropFirst().first.flatMap({ Int($0) }) else { return nil }
        var rest = Data(all[cut.upperBound...]); if let a = rest.firstIndex(of: UInt8(ascii: "{")), let z = rest.lastIndex(of: UInt8(ascii: "}")) { rest = Data(rest[a...z]) }
        return (status, rest)
    }
    static func play(_ b: Browser) {
        watch(b)
        let d = UserDefaults.standard, s = Frame.stage
        Task {
            try? await Task.sleep(for: .seconds(0.6))
            for u in (d.string(forKey: "aphelion.open") ?? "").split(separator: " ") { b.newTab(url: Address.site(String(u))!); try? await Task.sleep(for: .seconds(d.double(forKey: "aphelion.wait") + 0.1)) }
            for w in (d.string(forKey: "aphelion.show") ?? "").split(separator: " ") {
                next(String(w))
                switch w {
                case "tabs": s.open(b)
                case "back": s.close(b)
                case "home": b.current.back()
                case "shut": b.panel = nil
                case let x where x.hasPrefix("fav"): let f = b.prefs.favorites[Int(x.dropFirst(3)) ?? 0]; s.origin = CGRect(x: 60, y: 565, width: 70, height: 46); b.go(f.url)
                #if HANDLES
                case "handle": b.panel = .handle
                case "choose", "change", "bring": withAnimation(Motion.move) { b.naming = Naming(rawValue: String(w)) }
                #endif
                case "menu", "history", "downloads", "settings", "look", "news", "report": b.panel = Panel(rawValue: String(w))
                case "private": b.newTab(private: true)
                case "speed": b.speed()
                case "measure": b.speed(start: true)
                case let x where x.hasPrefix("probe"): let v = x.dropFirst(5).split(separator: ",").compactMap { Double($0) }; b.meter.pretend(v.first ?? 348, v.last ?? 94); b.probing = true
                case "hush": b.hush()
                case "desktop": b.setDesktop(!b.desktop(b.current.url, b.current), b.current)
                case let x where x.hasPrefix("size"): b.setSize(Int(x.dropFirst(4)) ?? 100, b.current)
                case "older": b.prefs.older()
                // sort:Reading,Garden – a group for every name, and the tabs dealt out to them.
                case let x where x.hasPrefix("sort:"): let g = x.dropFirst(5).split(separator: ",").map { b.addGroup(String($0)) }; for (i, t) in b.tabs.enumerated() where !t.atHome { b.move(t, to: g[i % g.count].id) }
                // Every empty tab gone, and the first one in front.
                case "tidy": for t in b.tabs where t.atHome && b.tabs.count > 1 { b.close(t) }; if let f = b.tabs.first { b.select(f) }
                // The switch on, without closing the tabs that are open now.
                case "bolted": b.prefs.lock = true
                case let x where x.hasPrefix("counted"): let v = x.dropFirst(7).split(separator: ",").compactMap { Int($0) }; b.prefs.pretend(v, total: v.reduce(0, +))
                case "week": b.prefs.pretend([184, 96, 212, 340, 128, 271, 153], total: 12480)
                case "figures": withAnimation(Motion.move) { b.prefs.countdown = Countdown(name: "Summer break", date: .now.addingTimeInterval(172 * 86400)); b.prefs.numbers = true }; if b.prefs.today == 0 { b.prefs.count(1284) }
                case let x where x.hasPrefix("many"): b.prefs.favorites = Array(Prefs.known.prefix(Int(x.dropFirst(4)) ?? 12))
                // For the store's pictures: made-up sites, so nobody else's logo is in them. The numbers are what was really counted.
                case "store": b.prefs.favorites = [("https://books.example/", "Books"), ("https://recipes.example/", "Recipes"), ("https://trains.example/", "Trains"), ("https://garden.example/", "Garden")].map { Favorite(url: URL(string: $0.0)!, title: $0.1) }; b.prefs.countdown = Countdown(name: "Summer break", date: .now.addingTimeInterval(172 * 86400)); b.prefs.numbers = true
                case let x where x.hasPrefix("down"): b.current.web?.scrollView.setContentOffset(CGPoint(x: 0, y: Double(x.dropFirst(4)) ?? 100), animated: false)
                case "type": withAnimation(Motion.move) { b.typing = true }
                case "next": withAnimation(Motion.move) { s.intro = (s.intro ?? 0) + 1 }
                case "small": b.current.small = true
                case "squeeze": for i in 0..<40 { b.current.squeeze(CGFloat(i % 20) / 19); try? await Task.sleep(for: .milliseconds(16)) }
                case "drag": for i in 0..<24 { s.drag(CGSize(width: 2, height: -Double(i) * 9), b); try? await Task.sleep(for: .milliseconds(16)) }; s.drop(CGSize(width: 2, height: -216), CGSize(width: 2, height: -300), b)
                case "swipe": for i in 0..<24 { s.drag(CGSize(width: Double(i) * 9, height: 2), b); try? await Task.sleep(for: .milliseconds(16)) }; s.drop(CGSize(width: 216, height: 2), CGSize(width: 330, height: 2), b)
                case "pull": s.prepare(b); withAnimation(Motion.move) { s.pull = CGSize(width: 20, height: -260) }
                case "slide": withAnimation(Motion.move) { s.slide = -170 }
                case "wait": try? await Task.sleep(for: .seconds(1.5))
                case let x where x.hasPrefix("intro"): s.galaxy.speed = 2.9; withAnimation(Motion.move) { s.intro = Int(x.dropFirst(5)) }
                case let x where x.hasPrefix("hold"): let y = (Double(x.dropFirst(4)) ?? 1) * Tab.need, t = b.current; t.rehearsing = true; for i in 1...30 { t.pull(y * Double(i) / 30, true); t.web?.scrollView.contentOffset.y = -y * Double(i) / 30; try? await Task.sleep(for: .milliseconds(16)) }
                case "let": let t = b.current; t.pull(t.pulled, false); t.rehearsing = false; if !t.returning { t.web?.scrollView.setContentOffset(.zero, animated: true) }
                case let x where x.hasPrefix("say:"): b.tell(String(x.dropFirst(4)).replacing("_", with: " "), "shield")
                case "end": b.current.progress = 1; b.current.loading = false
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
            next(nil)
        }
    }
}
#endif
