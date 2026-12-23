import Testing
import SwiftUI
import WebKit
@testable import Aphelion

private let google = Engine.named("Google")
private func u(_ s: String) -> URL { URL(string: s)! }

@Suite struct Addresses {
    @Test(arguments: [("spotify.com", "https://spotify.com"), ("  Example.org/a?b=c ", "https://Example.org/a?b=c"), ("http://old.example.com", "http://old.example.com"), ("localhost:3000/x", "http://localhost:3000/x"), ("192.168.1.1", "http://192.168.1.1"), ("https://a.b", "https://a.b")])
    func sites(_ typed: String, _ want: String) { #expect(Address.site(typed)?.absoluteString == want) }

    @Test(arguments: ["what is the moon", "moon", "3.14", "a@b.com", "hello.", "example.com:", "example.com:abc", "https://", "", "  "])
    func notSites(_ typed: String) { #expect(Address.site(typed) == nil) }

    @Test func searches() {
        #expect(Address.resolve("café & tea + 1", engine: google)?.absoluteString == "https://www.google.com/search?q=caf%C3%A9+%26+tea+%2B+1")
        #expect(Address.resolve("  ", engine: google) == nil)
    }
    @Test(arguments: Engine.all) func wordsComeBack(_ e: Engine) { #expect(Address.words(Address.search("1 + 1 & café?", engine: e)!) == "1 + 1 & café?") }
    @Test(arguments: [("https://en.wikipedia.org/wiki/Moon", "en.wikipedia.org/wiki/Moon"), ("https://a.org/", "a.org"), ("http://a.org/", "http://a.org/"), ("https://www.google.com/search?q=a+b", "a b")]) func plain(_ a: String, _ b: String) { #expect(Address.plain(u(a)) == b); #expect(Address.resolve(b, engine: google) != nil) }
    @Test func noWords() { #expect(Address.words(u("https://www.google.com/maps?q=x")) == nil); #expect(Address.words(u("https://example.com/search?q=x")) == nil) }
    @Test(arguments: [("Comet - Wikipedia", "en.wikipedia.org", "Comet"), ("A - B | YouTube", "www.youtube.com", "A - B"), ("Wikipedia", "wikipedia.org", "Wikipedia"), (" - Wikipedia", "wikipedia.org", " - Wikipedia"), ("Wikipedia - Comet", "wikipedia.org", "Wikipedia - Comet")]) func shortTitles(_ t: String, _ h: String, _ s: String) { #expect(Address.short(t, h) == s) }
    @Test(arguments: [("open.spotify.com", "Spotify"), ("bbc.co.uk", "BBC"), ("www.youtube.com", "YouTube"), ("localhost", "Localhost"), ("x.com", "X")]) func names(_ h: String, _ n: String) { #expect(Address.name(h) == n) }
}

@Suite struct Suggestions {
    let visits = [Visit(url: u("https://news.example.com/moon-landing"), title: "Moon landing", count: 3, last: .now), Visit(url: u("https://github.com/"), title: "GitHub", count: 9, last: .now), Visit(url: Address.search("moon base", engine: google)!, title: "moon base - Google", count: 1, last: .now)]
    let favorites = [Favorite(url: u("https://open.spotify.com/"), title: "Spotify")]
    private func find(_ t: String, tabs: [(id: UUID, title: String, url: URL)] = []) -> (list: [Suggestion], rest: String?) { Suggestion.find(t, visits: visits, favorites: favorites, tabs: tabs, engine: google) }

    @Test func nothingTyped() { #expect(find(" ").list.isEmpty) }
    @Test func completesASite() {
        let r = find("gi"); #expect(r.rest == "thub.com"); #expect(r.list.first?.title == "github.com"); #expect(r.list.first?.url == u("https://github.com/"))
    }
    @Test func favoritesByName() { let r = find("spo"); #expect(r.rest == nil); #expect(r.list.first?.url == u("https://open.spotify.com/")); #expect(r.list.contains { $0.kind == .search && $0.title == "spo" }) }
    @Test func searchComesFirstForWords() { let r = find("moon"); #expect(r.rest == nil); #expect(r.list.first?.kind == .search); #expect(r.list.contains { $0.kind == .history && $0.title == "Moon landing" }); #expect(r.list.contains { $0.title == "moon base" && $0.kind == .search }) }
    @Test func openTabs() { let id = UUID(), r = find("moon", tabs: [(id, "The moon", u("https://a.org/"))]); #expect(r.list.contains { $0.kind == .tab(id) }) }
    @Test func neverTooMany() { let many = (0..<50).map { Visit(url: u("https://a.org/\($0)"), title: "moon \($0)", count: 1, last: .now) }; #expect(Suggestion.find("moon", visits: many, favorites: [], tabs: [], engine: google).list.count == 5) }
}

@Suite struct Memories {
    private func file() -> URL { URL.temporaryDirectory.appending(path: UUID().uuidString) }
    @Test func historyCountsAndForgets() {
        let h = History(file: nil, most: 3), old = Date.now.addingTimeInterval(-7200)
        h.visit(u("https://a.org/"), "A", at: old); h.visit(u("https://b.org/"), "B"); h.visit(u("https://b.org/"), ""); h.visit(u("about:blank"), "No")
        #expect(h.visits.map(\.count) == [2, 1]); #expect(h.visits[0].title == "B")
        h.remove(since: .now.addingTimeInterval(-3600)); #expect(h.visits.map(\.title) == ["A"])
        for i in 0..<5 { h.visit(u("https://c.org/\(i)"), "") }; #expect(h.visits.count == 3)
    }
    @Test func historyByDay() {
        let h = History(file: nil); h.visit(u("https://a.org/"), "Apples", at: .now.addingTimeInterval(-86400 * 2)); h.visit(u("https://b.org/"), "Bread")
        #expect(h.days().count == 2); #expect(h.days()[0].visits[0].title == "Bread"); #expect(h.days(matching: "APP").count == 1); #expect(h.days(matching: "zzz").isEmpty)
    }
    @Test func historyIsStillThere() { let f = file(); let h = History(file: f); h.visit(u("https://a.org/"), "A"); h.save(now: true); #expect(History(file: f).visits == h.visits) }
    @Test func settingsAreStillThere() {
        let d = UserDefaults(suiteName: UUID().uuidString)!, p = Prefs(d); #expect(p.shield && !p.lock && !p.introduced && p.favorites.count == 5)
        p.engine = "Ecosia"; p.shield = false; p.open = ["a.org"]; p.toggle(u("https://a.org/"), "A"); p.count(4)
        let q = Prefs(d); #expect(q.engine == "Ecosia" && !q.shield && q.open == ["a.org"] && q.favorites.last?.title == "A" && q.week == 4)
        q.toggle(u("https://a.org/"), "A"); #expect(q.favorites.count == 5)
    }
    @Test func onlyAWeekIsCounted() { let p = Prefs(UserDefaults(suiteName: UUID().uuidString)!); for i in (0..<10).reversed() { p.count(1, at: .now.addingTimeInterval(Double(-i) * 86400)) }; #expect(p.week == 7); #expect(p.blocked.count == 7) }
}

@Suite(.serialized) struct Tabs {
    private func make(_ file: URL? = nil) -> Browser { Browser(prefs: Prefs(UserDefaults(suiteName: UUID().uuidString)!), history: History(file: nil), file: file) }
    @Test func thereIsAlwaysATab() { let b = make(); #expect(b.tabs.count == 1 && b.current.atHome); b.close(b.current); #expect(b.tabs.count == 1 && b.current.atHome); b.closeAll(private: false); #expect(b.tabs.count == 1) }
    @Test func closingGoesToTheNeighbor() { let b = make(), a = b.current, c = b.newTab(), d = b.newTab(); b.select(c); b.close(c); #expect(b.current === d); b.close(d); #expect(b.current === a) }
    @Test func privateTabsStandApart() {
        let b = make(), a = b.current; b.newTab(private: true); #expect(b.isPrivate && b.tabs.count == 1 && b.privates.count == 1)
        _ = Browser.privateStore; #expect(Browser.store?.isPersistent == false)
        b.close(b.current); #expect(!b.isPrivate && b.current === a && Browser.store == nil)
    }
    @Test func showingPrivateMakesOne() { let b = make(); b.show(private: true); #expect(b.isPrivate); b.show(private: true); #expect(b.privates.count == 1); b.show(private: false); #expect(!b.isPrivate && b.privates.isEmpty) }
    /// An empty private tab goes away when you leave it. One with a page stays.
    @Test func privatePagesStay() { let b = make(); b.newTab(private: true, url: u("https://a.invalid/")); b.show(private: false); #expect(!b.isPrivate && b.privates.count == 1); b.show(private: true); #expect(b.current.url == u("https://a.invalid/")); b.closeAll(private: true); #expect(b.privates.isEmpty && !b.isPrivate) }
    @Test func tabsAreStillThere() {
        let f = URL.temporaryDirectory.appending(path: UUID().uuidString), b = make(f); b.newTab(url: u("https://a.invalid/x"), behind: true); b.newTab(private: true, url: u("https://secret.invalid/")); b.save(now: true)
        let c = make(f); #expect(c.tabs.count == 2 && c.privates.isEmpty && !c.isPrivate); #expect(c.tabs[1].url == u("https://a.invalid/x") && !c.tabs[1].atHome)
        #expect(try! !String(contentsOf: f, encoding: .utf8).contains("secret"))
    }
    @Test func closedTabsComeBack() { let b = make(), t = b.newTab(url: u("https://a.invalid/")); b.close(t); #expect(b.closed.count == 1); b.reopen(); #expect(b.current.url == u("https://a.invalid/") && b.closed.isEmpty); let p = b.newTab(private: true, url: u("https://b.invalid/")); b.close(p); #expect(b.closed.isEmpty) }
    @Test func linksFromOtherApps() { let b = make(); b.arrive(u("aphelion://open?url=https%3A%2F%2Fa.invalid%2F")); #expect(b.current.url == u("https://a.invalid/")); b.arrive(u("aphelion://open?url=javascript%3Aalert(1)")); b.arrive(u("file:///etc/passwd")); #expect(b.tabs.count == 1) }
    @Test func blockingPerSite() { let b = make(), t = b.newTab(url: u("https://www.a.invalid/")); #expect(b.blocks(t.url)); b.setBlocks(false, t); #expect(!b.blocks(u("https://a.invalid/other")) && b.blocks(u("https://b.invalid/"))); b.prefs.shield = false; #expect(!b.blocks(u("https://b.invalid/"))) }
}

@Suite struct Blocking {
    @Test func domains() {
        let h = Hosts(Data("ads.example\nb.org\ntracker.net".utf8)); for x in ["ads.example", "deep.ads.example", "B.org", "tracker.net"] { #expect(h.contains(x)) }
        for x in ["example", "sads.example", "org", "", "b.org.evil.com"] { #expect(!h.contains(x)) }
        #expect(!Hosts(Data()).contains("a"))
    }
    @Test func knownTrackers() { #expect(Blocker.shared.count(["ad.doubleclick.net", "www.google-analytics.com", "wikipedia.org"]) == 2) }
    @Test func rulesLoad() async { await Blocker.shared.ready(); #expect(Blocker.shared.rules.count == 2) }
}

@Suite struct Small {
    @Test func downloadNames() throws {
        let f = URL.temporaryDirectory.appending(path: UUID().uuidString); try FileManager.default.createDirectory(at: f, withIntermediateDirectories: true)
        #expect(Downloads.free("a b.jpg", in: f).lastPathComponent == "a b.jpg"); try Data().write(to: f.appending(path: "a b.jpg")); #expect(Downloads.free("a b.jpg", in: f).lastPathComponent == "a b 2.jpg")
        let up = Downloads.free("../../x", in: f); #expect(up.deletingLastPathComponent().standardizedFileURL.path() == f.standardizedFileURL.path()); #expect(Downloads.free("..", in: f).lastPathComponent == "Download")
    }
    @Test func iconsStayOnTheirGrid() {
        for n in Array(IconData.all.keys) + Array(Icon.own.keys) { let p = Icon.parts(n); #expect(!p.isEmpty, "\(n)"); for x in p { let b = x.path.boundingRect; #expect(b.minX >= 0 && b.minY >= 0 && b.maxX <= 20 && b.maxY <= 20, "\(n)") } }
    }
    @Test func homeFitsEveryScreen() {
        for (s, safe) in [(CGSize(width: 320, height: 568), EdgeInsets(top: 20, leading: 0, bottom: 0, trailing: 0)), (CGSize(width: 402, height: 874), EdgeInsets(top: 62, leading: 0, bottom: 34, trailing: 0)), (CGSize(width: 874, height: 402), EdgeInsets(top: 20, leading: 62, bottom: 20, trailing: 62)), (CGSize(width: 700, height: 740), EdgeInsets(top: 30, leading: 0, bottom: 20, trailing: 0))] {
            let p = Place(s, safe), g = Seats(size: s, top: safe.top, bottom: safe.bottom).home.spot
            #expect(p.sky.minY >= 0 && p.text.maxY <= s.height - safe.bottom - 70 && p.text.height > 100, "\(s)"); #expect(!p.text.intersects(p.sky), "\(s)"); #expect(p.sky.contains(g), "\(s)")
        }
    }
    @Test func greetingsAtEveryHour() { for h in 0..<168 { #expect(!Greeting.all(Date(timeIntervalSinceReferenceDate: Double(h) * 3600)).isEmpty) } }
    @Test func problemsInPlainWords() { #expect(Tab.reason(NSURLErrorCannotFindHost, "a.org") == "There is no site at a.org."); #expect(Tab.reason(-9999, "a.org") == "a.org could not be opened.") }
}

@MainActor @Suite struct Space {
    private let seats = Seats(size: CGSize(width: 402, height: 874), top: 62, bottom: 34)
    private func home() -> Galaxy { let g = Galaxy(); g.goal = seats.home; g.settle(); g.step(0.008, calm: false); return g }

    /// The stars of the logo must lie in the logo, or it jumps when they take over from iOS's picture.
    @Test func starsLieInTheLogo() {
        // Large, because iOS measures curves too roughly when all of it is only one point wide.
        let logo = Mark.path.applying(CGAffineTransform(scaleX: 1000, y: 1000)); #expect(Mark.ring.count == 256)
        for (i, r) in Mark.ring.enumerated() {
            let a = Double(i) / 256 * 2 * .pi, at = { (k: Double) in CGPoint(x: 1000 * (0.5 + Double(Mark.hole.x) + cos(a) * k), y: 1000 * (0.5 + Double(Mark.hole.y) + sin(a) * k)) }, near = Double(r.x), far = Double(r.y)
            #expect(near > 0.1 && far > near && far < 0.8, "\(i)"); let on = logo.contains(at((near + far) / 2), eoFill: true), off = logo.contains(at(near * 0.96), eoFill: true) || logo.contains(at(far * 1.03), eoFill: true); #expect(on && !off, "\(i)")
        }
    }
    @Test func theLogoStartsWhereIOSShowsIt() {
        let g = Galaxy(); g.pour(from: seats.logo(seats.home), to: seats.home, slow: false)
        #expect(g.pouring); let s = g.spot([0, 0, 0]).at; #expect(abs(s.x - 201) < 0.01 && abs(s.y - 437) < 0.01)
        for _ in 0..<400 { g.step(1 / 120, calm: false) }
        #expect(!g.pouring); #expect(abs(g.seat.spot.y - seats.home.spot.y) < 1 && abs(g.seat.above - seats.home.above) < 0.01)
    }
    @Test func theGalaxyFollowsYourFinger() {
        let g = home(), a = SIMD3(50.0, 0, 10), n = 0.3, b = SIMD3(a.x * cos(n) - a.z * sin(n), 0, a.x * sin(n) + a.z * cos(n)), to = g.spot(b).at
        g.touch(g.spot(a).at); g.touch(to); let now = g.spot(a).at; #expect(hypot(now.x - to.x, now.y - to.y) < 0.5); g.release()
    }
    /// The flight goes through every step, and never jumps on the way.
    @Test func theFlightIsOneLine() {
        let all = [seats.hello, seats.engine, seats.favorites, seats.lock, seats.done]
        for (i, s) in all.enumerated() { let w = Seats.way(all, Double(i)).list; #expect(zip(w, s.list).allSatisfy { abs($0 - $1) < 1e-6 }, "\(i)") }
        var was = Seats.way(all, 0).list; for k in 1...4000 { let w = Seats.way(all, Double(k) / 1000).list; #expect(zip(w, was).allSatisfy { abs($0 - $1) < 1.2 }, "\(k)"); was = w }
    }
    @Test func starsLandOnce() {
        let g = home(), s = Sparks(), p = UnsafeMutablePointer<Sparks.Point>.allocate(capacity: Sparks.most); defer { p.deallocate() }
        var landed: [SIMD2<Double>] = []; s.landed = { landed.append($0) }
        for n in 0..<12 { s.add("\(n)", n, from: CGPoint(x: 100, y: 600), wait: Double(n) * 0.1) }; s.close(); #expect(s.busy)
        for _ in 0..<400 { let n = s.step(0.01, g, scale: 3, into: p); #expect(n <= Sparks.most); #expect((0..<n).allSatisfy { p[$0].x.isFinite && p[$0].y.isFinite && p[$0].a >= 0 }) }
        #expect(landed.count == 12 && Set(landed).count == 12); #expect(landed == (0..<12).map(s.place)); #expect(!s.busy)
        s.remove("3"); #expect(!s.has("3") && s.has("4")); s.clear(); #expect(s.isEmpty)
    }
    @Test func lightGrowsWhereAStarLands() {
        let b = Build(), at = SIMD2(40.0, 10.0); func now(_ p: SIMD2<Double>) -> Double { b.light(p, (p.x * p.x + p.y * p.y).squareRoot()) }
        #expect(now(at) < 0.01); b.spots[at] = 1; for _ in 0..<200 { b.step(0.01) }; #expect(now(at) > 0.7); #expect(now([-60, 0]) < 0.02)
        b.spots[at] = nil; b.all = 1; for _ in 0..<400 { b.step(0.01) }; #expect(abs(now([-60, 0]) - 0.75) < 0.01); #expect(!b.moving)
    }
}

@MainActor @Suite struct PrivateLock {
    private func browser(lock: Bool) -> Browser {
        let d = UserDefaults(suiteName: UUID().uuidString)!, p = Prefs(d); p.lock = lock
        return Browser(prefs: p, history: History(file: nil), file: nil)
    }
    @Test func aNewPrivateTabIsLocked() { let b = browser(lock: true); b.newTab(private: true); #expect(b.isPrivate && b.sealed) }
    @Test func withoutTheLockItIsOpen() { let b = browser(lock: false); b.newTab(private: true); #expect(b.isPrivate && !b.sealed) }
    @Test func leavingLocksAgain() {
        let b = browser(lock: true); b.newTab(private: true); b.lock.passed(); #expect(!b.sealed)
        b.newTab(private: true); #expect(!b.sealed)
        b.show(private: false); #expect(b.sealed)
        b.show(private: true); #expect(b.isPrivate && b.sealed)
    }
    @Test func nothingLoadsBeforeItsYou() {
        let b = browser(lock: true), t = b.newTab(private: true, url: u("https://example.com/")); #expect(b.sealed && !t.loading)
        b.lock.passed(); #expect(t.loading); t.stop()
    }
    @Test func panelsCloseWithTheLock() { let b = browser(lock: true); b.newTab(private: true); b.lock.passed(); b.panel = .menu; b.typing = true; b.seal(); #expect(b.panel == nil && !b.typing && b.sealed) }
    @Test func closingTheLastOneLocks() { let b = browser(lock: true); let t = b.newTab(private: true); b.lock.passed(); b.close(t); #expect(!b.isPrivate && b.sealed && b.privates.isEmpty) }
    @Test func emptyPrivateTabsGoAway() { let b = browser(lock: true); b.newTab(private: true); b.show(private: false); #expect(b.privates.isEmpty) }
}

@MainActor @Suite struct TabGroups {
    private func browser() -> Browser { Browser(prefs: Prefs(UserDefaults(suiteName: UUID().uuidString)!), history: History(file: nil), file: nil) }
    @Test func aGroupShowsItsOwnTabs() {
        let b = browser(), a = b.current, g = b.addGroup("Trip", with: a); b.newTab(); #expect(b.list.count == 2)
        b.enter(g.id); #expect(b.list.count == 1 && b.current === a)
        let n = b.newTab(); #expect(n.group == g.id && b.list.count == 2 && b.tabs.count == 3)
    }
    @Test func closingTheLastInAGroupLeavesIt() { let b = browser(), g = b.addGroup("Trip", with: b.current); b.newTab(); b.enter(g.id); b.close(b.current); #expect(b.group == nil && b.tabs.count == 1 && b.current === b.tabs[0]) }
    @Test func removingAGroupKeepsItsTabs() { let b = browser(), g = b.addGroup("Trip", with: b.current); b.enter(g.id); b.removeGroup(g.id); #expect(b.group == nil && b.tabs.count == 1 && b.tabs[0].group == nil) }
    @Test func order() { let b = browser(), x = b.current, y = b.newTab(), z = b.newTab(); b.move(z.id, onto: x.id); #expect(b.tabs.map(\.id) == [z.id, x.id, y.id]); b.move(z.id, onto: y.id); #expect(b.tabs.map(\.id) == [x.id, y.id, z.id]) }
    @Test func aTabFromElsewhereLeavesTheGroup() { let b = browser(), first = b.current, second = b.newTab(), g = b.addGroup("Trip", with: second); b.enter(g.id); b.select(first); #expect(b.group == nil && b.current === first) }
    @Test func theyAreThereNextTime() async throws {
        let f = URL.temporaryDirectory.appending(path: "\(UUID()).json"), d = UserDefaults(suiteName: UUID().uuidString)!
        let b = Browser(prefs: Prefs(d), history: History(file: nil), file: f), g = b.addGroup("Trip", with: b.current); b.enter(g.id); b.save(now: true)
        let again = Browser(prefs: Prefs(d), history: History(file: nil), file: f); #expect(again.groups == [g] && again.group == g.id && again.list.count == 1)
    }
}

@MainActor @Suite struct Around {
    /// The black shape has to lie exactly under the real island, or you see two of them.
    @Test func theIslandIsWhereItIs() {
        let pro = Island.place(CGSize(width: 402, height: 874), 62, model: "iPhone19,2"), old = Island.place(CGSize(width: 393, height: 852), 59, model: "iPhone15,2"), air = Island.place(CGSize(width: 420, height: 912), 68, model: "iPhone18,4")
        #expect(pro == CGRect(x: 153.5, y: 14, width: 95, height: 37)); #expect(old == CGRect(x: 133.5, y: 11, width: 126, height: 37)); #expect(air?.minY == 20)
        // No island, on its side, and a phone nobody knows yet.
        #expect(Island.place(CGSize(width: 390, height: 844), 47, model: "iPhone17,5") == nil); #expect(Island.place(CGSize(width: 874, height: 402), 0, model: "iPhone19,2") == nil); #expect(Island.place(CGSize(width: 402, height: 874), 62, model: "iPhone99,1")?.width == 126)
    }
    @Test func theLineGoesAroundOnce() {
        let b = CGRect(x: 100, y: 14, width: 132, height: 43); #expect(Ring.rim(b, 0) == CGPoint(x: 166, y: 14)); #expect(abs(Ring.rim(b, 0.5).y - 57) < 0.01); #expect(abs(Ring.rim(b, 0.5).x - 166) < 0.01)
        var last = Ring.rim(b, 0); let step = (2 * (132 - 43) + 43 * Double.pi) / 400
        for i in 1...400 { let p = Ring.rim(b, Double(i) / 400); #expect(abs(hypot(p.x - last.x, p.y - last.y) - step) < 0.03); #expect(b.insetBy(dx: -0.01, dy: -0.01).contains(p)); last = p }
    }
    /// Only a pull that went far enough loads the page again, and only when you let go.
    @Test func pullToReload() {
        let t = Tab(url: URL(string: "https://a.org")!); t.atHome = false
        t.pull(40, true); #expect(t.pulling); t.pull(30, false); #expect(!t.spun); t.pull(0, false); #expect(!t.pulling)
        t.pull(20, true); t.pull(Tab.need + 5, true); #expect(!t.spun); t.pull(Tab.need, false); #expect(t.spun)
        // Pulled far and pushed back again: nothing happens.
        let u = Tab(url: URL(string: "https://b.org")!); u.atHome = false; u.pull(90, true); u.pull(30, true); u.pull(28, false); #expect(!u.spun)
        // Nothing to pull on the home screen.
        let h = Tab(); h.pull(90, true); h.pull(90, false); #expect(!h.pulling && !h.spun)
    }
}
