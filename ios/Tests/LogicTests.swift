import Testing
import SwiftUI
import WebKit
import CryptoKit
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
    @Test(arguments: [("https://en.m.wikipedia.org/wiki/Moon", "en.wikipedia.org", "https://en.wikipedia.org/wiki/Moon"), ("https://m.youtube.com/a?b=c", "youtube.com", "https://youtube.com/a?b=c"), ("https://www.a.org/", "a.org", "https://www.a.org/"), ("https://m.org/", "m.org", "https://m.org/")])
    func phoneAndComputer(_ a: String, _ site: String, _ wide: String) { #expect(Address.site(of: u(a)) == site); #expect(Address.wide(u(a)).absoluteString == wide) }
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
    @Test func theHomeScreenIsStillThere() {
        let d = UserDefaults(suiteName: UUID().uuidString)!, p = Prefs(d); #expect(!p.numbers && p.countdown == nil && p.total == 0 && p.lists)
        p.numbers = true; p.countdown = Countdown(name: "Trip", date: .now.addingTimeInterval(5 * 86400)); p.lists = false; p.desktop = ["a.org"]; p.sizes = ["b.org": 130]; p.count(3); p.count(4)
        let q = Prefs(d); #expect(q.numbers && q.countdown?.name == "Trip" && q.countdown?.left() == 5 && !q.lists && q.desktop == ["a.org"] && q.sizes == ["b.org": 130] && q.today == 7 && q.total == 7); #expect(abs(q.since.timeIntervalSince(p.since)) < 1)
    }
    /// The week goes, the sum stays. Who had Aphelion before starts with the week it still knows.
    @Test func theSumIsNeverForgotten() {
        let d = UserDefaults(suiteName: UUID().uuidString)!, p = Prefs(d); for i in (0..<10).reversed() { p.count(1, at: .now.addingTimeInterval(Double(-i) * 86400)) }; #expect(p.week == 7 && p.total == 10 && p.today == 1)
        let e = UserDefaults(suiteName: UUID().uuidString)!, old = Date.now.addingTimeInterval(-3 * 86400); e.set([Prefs.day(old): 5, Prefs.day(): 2], forKey: "blocked"); let q = Prefs(e); #expect(q.total == 7); #expect(Prefs.day(q.since) == Prefs.day(old))
    }
    @Test func daysUntil() {
        func c(_ n: Int, _ s: String = "Trip") -> (String, String) { Countdown(name: s, date: Calendar.current.date(byAdding: .day, value: n, to: .now)!).words() }
        #expect(c(12) == ("12", "days until\nTrip")); #expect(c(1) == ("1", "day until\nTrip")); #expect(c(0) == ("Today", "Trip")); #expect(c(-1) == ("1", "day since\nTrip")); #expect(c(3, "") == ("3", "days left"))
        // Late in the evening tomorrow is still one day away.
        let k = Countdown(name: "", date: Calendar.current.date(byAdding: .day, value: 1, to: .now)!), night = Calendar.current.date(bySettingHour: 23, minute: 59, second: 0, of: .now)!; #expect(k.left(night) == 1)
    }
    @Test func onlyAWeekIsCounted() { let p = Prefs(UserDefaults(suiteName: UUID().uuidString)!); for i in (0..<10).reversed() { p.count(1, at: .now.addingTimeInterval(Double(-i) * 86400)) }; #expect(p.week == 7); #expect(p.blocked.count == 7) }
}

@Suite struct SpeedTests {
    private func marks(_ seconds: Double, _ bytes: (Double) -> Double) -> [Meter.Mark] { (0...Int(seconds * 10)).map { let t = Double($0) / 10; return Meter.Mark(t: t, n: Int(bytes(t))) } }
    @Test func theSlowStartDoesNotCount() {
        // Nothing for a second, then 12.5 million bytes every second: 100 megabits.
        let m = marks(6) { max(0, $0 - 1) * 12_500_000 }; #expect(abs(Meter.rate(m) - 100) < 1); #expect(Meter.rate([]) == 0); #expect(Meter.rate(marks(3) { _ in 0 }) == 0)
    }
    @Test func stopsWhenItIsSteady() {
        #expect(Meter.steady(marks(4) { $0 * 1_000_000 })); #expect(!Meter.steady(marks(3) { $0 * 1_000_000 }))
        #expect(!Meter.steady(marks(5) { $0 * $0 * 1_000_000 })); #expect(!Meter.steady(marks(5) { _ in 0 }))
    }
    @Test(arguments: [(0.417, "0.42"), (0.999, "1.0"), (9.44, "9.4"), (9.96, "10"), (94.4, "94"), (347.6, "348")]) func numbers(_ v: Double, _ s: String) { #expect(Speed.number(v) == s) }
    @Test func whatItIsGoodFor() {
        #expect(Speed(down: 300, up: 90, delay: 11, mobile: false).words.contains("everything")); #expect(Speed(down: 300, up: 2, delay: 11, mobile: false).words.contains("HD video"))
        #expect(Speed(down: 300, up: 90, delay: 400, mobile: false).words.contains("lag")); #expect(Speed(down: 0.3, up: 0.1, delay: 900, mobile: true).words.contains("Slow"))
    }
    @Test func earlierOnesAreStillThere() {
        let f = URL.temporaryDirectory.appending(path: UUID().uuidString), s = [Speed(down: 10, up: 2, delay: 30, mobile: true)]; Files.write(s, f)
        let m = Meter(file: f); #expect(m.past.count == 1 && m.past[0].mobile); m.remove(m.past[0]); #expect(Meter(file: f).past.isEmpty)
    }
    @Test func fasterTurnsFaster() { #expect(Galaxy.hurry(0) == 0); #expect(Galaxy.hurry(10) < Galaxy.hurry(100)); #expect(Galaxy.hurry(1e9) <= 3.2) }
    @Test func isSuggested() {
        func has(_ t: String) -> Bool { Suggestion.find(t, visits: [], favorites: [], tabs: [], engine: google).list.contains { $0.kind == .speed } }
        #expect(has("speed") && has("speedtest") && has("Speed test")); #expect(!has("sp") && !has("speedway")); #expect(Suggestion.find("speed", visits: [], favorites: [], tabs: [], engine: google).list.first?.kind == .search); #expect(Door(URL(string: "aphelion://speed")!) == .speed)
    }
}

@Suite struct WhereItStops {
    @Test func verdicts() {
        #expect(Reach.judge(page: "HTTP/1.0 200 OK\r\n\r\nSuccess", plain: true, mobile: false) == .site); #expect(Reach.judge(page: "HTTP/1.1 302 Found\r\nLocation: http://hotel", plain: false, mobile: false) == .signIn)
        #expect(Reach.judge(page: nil, plain: true, mobile: false) == .names); #expect(Reach.judge(page: nil, plain: false, mobile: true) == .silent(mobile: true))
    }
    @Test(arguments: ["localhost", "192.168.1.1", "printer.local", "router", ""]) func notAtHome(_ h: String) { #expect(!Reach.helps(NSURLErrorTimedOut, h)) }
    @Test func onlyWhenItCanBeTheConnection() { #expect(Reach.helps(NSURLErrorTimedOut, "example.com")); #expect(!Reach.helps(NSURLErrorServerCertificateHasBadDate, "example.com")) }
}

@Suite struct Forgetting {
    @Test func oldHistoryGoesByItself() {
        let p = Prefs(UserDefaults(suiteName: UUID().uuidString)!), h = History(file: nil); #expect(p.keep == 0)
        h.visit(u("https://old.org/"), "Old", at: .now.addingTimeInterval(-10 * 86400)); h.visit(u("https://new.org/"), "New")
        let b = Browser(prefs: p, history: h, file: nil); #expect(h.visits.count == 2)
        p.keep = 30; b.tidy(); #expect(h.visits.count == 2); p.keep = 7; b.tidy(); #expect(h.visits.map(\.title) == ["New"])
    }
}

@Suite(.serialized) struct Tabs {
    private func make(_ file: URL? = nil) -> Browser { Browser(prefs: Prefs(UserDefaults(suiteName: UUID().uuidString)!), history: History(file: nil), file: file) }
    @Test func thereIsAlwaysATab() { let b = make(); #expect(b.tabs.count == 1 && b.current.atHome); b.close(b.current); #expect(b.tabs.count == 1 && b.current.atHome); b.closeAll(private: false); #expect(b.tabs.count == 1) }
    @Test func closingGoesToTheNeighbor() { let b = make(), a = b.current, c = b.newTab(), d = b.newTab(); b.select(c); b.close(c); #expect(b.current === d); b.close(d); #expect(b.current === a) }
    @Test func privateTabsStandApart() {
        let b = make(), a = b.current; b.newTab(private: true); #expect(b.isPrivate && b.tabs.count == 1 && b.privates.count == 1)
        _ = Browser.privateStore(tor: false); #expect(Browser.store?.isPersistent == false)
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
    /// A site stays as you want it, also under the address it has for phones. What you choose in private tabs is gone with them.
    @Test func everySiteTheWayYouLikeIt() {
        let b = make(), t = b.newTab(url: u("https://en.m.a.invalid/")); #expect(!b.desktop(t.url, t) && b.size(t.url, t) == 100)
        b.setDesktop(true, t); b.setSize(130, t); #expect(b.prefs.desktop == ["en.a.invalid"] && b.prefs.sizes == ["en.a.invalid": 130]); #expect(b.desktop(u("https://en.a.invalid/x"), t) && b.size(u("https://en.a.invalid/x"), t) == 130 && !b.desktop(u("https://b.invalid/"), t))
        let p = b.newTab(private: true, url: u("https://b.invalid/")); b.setDesktop(true, p); b.setSize(150, p); #expect(b.desktop(p.url, p) && b.size(p.url, p) == 150); #expect(!b.desktop(p.url, t) && b.prefs.sizes.count == 1 && b.prefs.desktop.count == 1)
        b.close(p); let n = b.newTab(private: true, url: u("https://b.invalid/")); #expect(!b.desktop(n.url, n) && b.size(n.url, n) == 100); b.setSize(100, t); #expect(b.prefs.sizes.isEmpty)
    }
    @Test func blockingPerSite() { let b = make(), t = b.newTab(url: u("https://www.a.invalid/")); #expect(b.blocks(t.url)); b.setBlocks(false, t); #expect(!b.blocks(u("https://a.invalid/other")) && b.blocks(u("https://b.invalid/"))); b.prefs.shield = false; #expect(!b.blocks(u("https://b.invalid/"))) }
}

@Suite struct Blocking {
    @Test func domains() {
        let h = Hosts(Data("ads.example\nb.org\ntracker.net".utf8)); for x in ["ads.example", "deep.ads.example", "B.org", "tracker.net"] { #expect(h.contains(x)) }
        for x in ["example", "sads.example", "org", "", "b.org.evil.com"] { #expect(!h.contains(x)) }
        #expect(!Hosts(Data()).contains("a"))
    }
    @Test func knownTrackers() { #expect(Blocker.shared.count(["ad.doubleclick.net", "www.google-analytics.com", "wikipedia.org"]) == 2) }
    @Test func rulesLoad() async { await Blocker.shared.ready(); for _ in 0..<120 where Blocker.shared.rules.count < 3 { try? await Task.sleep(for: .milliseconds(250)) }; #expect(Blocker.shared.rules.count == 3) }
    /// Standard leaves a site's own things alone, Strict doesn't, and Google keeps what only looks like an ad.
    @Test func standardAndStrict() async throws {
        func look(_ base: String, _ js: String) async throws -> String {
            let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent(); Blocker.shared.apply(true, to: c.userContentController)
            let w = WKWebView(frame: CGRect(x: 0, y: 0, width: 300, height: 300), configuration: c)
            w.loadHTMLString("<!doctype html><body><div class='adsbygoogle-box' id=a>ad</div>", baseURL: URL(string: base)); try await Task.sleep(for: .seconds(0.3)); for _ in 0..<60 where w.isLoading { try await Task.sleep(for: .milliseconds(100)) }
            return try await w.callAsyncJavaScript(js, contentWorld: .page) as? String ?? ""
        }
        let ad = "return getComputedStyle(document.getElementById('a')).display"
        // A blocked load fails at once with this in WebKit's words. Without a network it fails in other ones.
        let load = "return await new Promise(r => { const i = new Image(), t = performance.now(); i.onload = () => r('loaded'); i.onerror = () => r('stopped'); i.src = 'https://www.google-analytics.com/__utm.gif?' + t })"
        let v = try String(contentsOf: #require(Bundle.main.url(forResource: "rules-version", withExtension: "txt")), encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
        for strict in [false, true] {
            Blocker.shared.strict = strict; await Blocker.shared.ready()
            for _ in 0..<80 where !Blocker.shared.rules.contains(where: { $0.identifier == "ads-\(strict ? "strict" : "standard")-\(v)" }) { try await Task.sleep(for: .milliseconds(250)) }
            #expect(try await look("https://www.example.com/", ad) == "none"); #expect(try await look("https://www.google.com/search?q=moon", ad) == "block")
            #expect(try await look("https://www.example.com/", load) == "stopped"); #expect(try await look("https://www.google-analytics.com/", load) == (strict ? "stopped" : "loaded"))
        }
        Blocker.shared.strict = false; await Blocker.shared.ready()
    }
}

/// New block lists from the website: only whole and sound ones get in.
@Suite struct NewLists {
    private func pack(_ d: Data, size: Int? = nil) -> (Data, Lists.News.One) { let z = try! (d as NSData).compressed(using: .zlib) as Data; return (z, .init(file: "x.z", sha256: SHA256.hash(data: z).map { String(format: "%02x", $0) }.joined(), size: size ?? d.count)) }
    @Test func onlyWholeOnes() throws {
        let real = try Data(contentsOf: #require(Bundle.main.url(forResource: "hide", withExtension: "json"))), (z, o) = pack(real); #expect(Lists.open(z, o, like: "hide.json") == real)
        #expect(Lists.open(z.dropLast(9), o, like: "hide.json") == nil); #expect(Lists.open(z, .init(file: "x.z", sha256: String(repeating: "0", count: 64), size: o.size), like: "hide.json") == nil)
        let wrong = pack(real, size: 5); #expect(Lists.open(wrong.0, wrong.1, like: "hide.json") == nil)
        let short = pack(Data("[{\"action\":{\"type\":\"block\"}}]".utf8)); #expect(Lists.open(short.0, short.1, like: "hide.json") == nil)
        // It may never send you somewhere else.
        var bad = real; bad.removeLast(); bad.append(Data(#",{"action":{"type":"redirect"},"trigger":{"url-filter":".*"}}]"#.utf8)); let b = pack(bad); #expect(Lists.open(b.0, b.1, like: "hide.json") == nil)
    }
    @Test func theNewestIsUsed() throws {
        let f = URL.temporaryDirectory.appending(path: UUID().uuidString), l = Lists(folder: f, root: u("https://a.invalid/")); #expect(l.version == Lists.built && !Lists.built.isEmpty)
        for v in ["2020-01-01", "2099-01-01", "2099-01-02", "half", "../x"] { try FileManager.default.createDirectory(at: f.appending(path: v.replacing("/", with: "")), withIntermediateDirectories: true) }
        #expect(l.version == "2099-01-02"); #expect(l.file("ads.json", l.version)?.path().contains("2099-01-02") == true); #expect(l.file("ads.json", Lists.built)?.path().contains(".app/") == true)
        l.tidy(); #expect(l.version == "2099-01-02" && !FileManager.default.fileExists(atPath: f.appending(path: "2099-01-01").path())); l.refuse("2099-01-02"); #expect(l.version == Lists.built); UserDefaults.standard.removeObject(forKey: "lists.refused")
        #expect(!Lists.isVersion("2026-1-1") && !Lists.isVersion("..") && Lists.isVersion("2026-12-25"))
    }
    @Test func withoutANetworkNothingChanges() async { let l = Lists(folder: URL.temporaryDirectory.appending(path: UUID().uuidString), root: u("https://nothing.invalid/")); #expect(await l.look() == false); #expect(l.version == Lists.built) }
}

@Suite struct IconsOfSites {
    @Test func theBestComesFirst() {
        let html = #"<LINK REL="shortcut icon" href="/f.ico"><link rel=icon href=/s.svg><link rel='icon' sizes="32x32" href='x32.png'><link rel="icon" href="/x144.png?a=1&amp;b=2" sizes="144x144"><link rel=stylesheet href=/icon.css><link href="https://b.com/t.png" rel="apple-touch-icon"/>"#
        #expect(SiteIcons.links(html, u("https://a.org/x/")).map(\.absoluteString) == ["https://b.com/t.png", "https://a.org/x144.png?a=1&b=2", "https://a.org/x/x32.png", "https://a.org/f.ico", "https://a.org/favicon.ico"])
        #expect(SiteIcons.links("", u("https://a.org/")).map(\.absoluteString) == ["https://a.org/apple-touch-icon.png", "https://a.org/favicon.ico"])
    }
    /// All of them fill the same square. A black shape on nothing gets something light behind it.
    @Test func allTheSameShape() async throws {
        func made(_ side: CGFloat, _ f: (CGContext) -> Void) -> Data { let o = UIGraphicsImageRendererFormat(); o.scale = 1; o.opaque = false; return UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: o).pngData { f($0.cgContext) } }
        func look(_ d: Data) async throws -> (corner: [Int], middle: [Int]) {
            let i = try #require(await SiteIcons.drawn(d).flatMap { UIImage(data: $0)?.cgImage }); #expect(i.width == 180 && i.height == 180)
            func at(_ x: Int, _ y: Int) -> [Int] { var p = [UInt8](repeating: 0, count: 4); let c = CGContext(data: &p, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!; c.draw(i, in: CGRect(x: -x, y: -y, width: 180, height: 180)); return p.map(Int.init) }
            return (at(1, 1), at(90, 90))
        }
        let full = try await look(made(180) { $0.setFillColor(UIColor.red.cgColor); $0.fill(CGRect(x: 0, y: 0, width: 180, height: 180)) }); #expect(full.corner[0] > 200 && full.corner[3] == 255)
        let round = try await look(made(180) { $0.setFillColor(UIColor.blue.cgColor); $0.addPath(UIBezierPath(roundedRect: CGRect(x: 0, y: 0, width: 180, height: 180), cornerRadius: 36).cgPath); $0.fillPath() }); #expect(round.corner[2] > 200 && round.corner[3] == 255)
        let dark = try await look(made(64) { $0.setFillColor(UIColor.black.cgColor); $0.fillEllipse(in: CGRect(x: 8, y: 8, width: 48, height: 48)) }); #expect(dark.corner[0] > 200 && dark.middle[0] < 40)
        let light = try await look(made(64) { $0.setFillColor(UIColor.white.cgColor); $0.fillEllipse(in: CGRect(x: 8, y: 8, width: 48, height: 48)) }); #expect(light.corner[0] < 60 && light.middle[0] > 200)
        #expect(await SiteIcons.drawn(Data("<html>".utf8)) == nil)
    }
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
            // With more to show everything starts higher, up to a point. The galaxy goes along.
            for need in [CGFloat(200), 340, 900] { let q = Place(s, safe, need: need), h = Seats(size: s, top: safe.top, bottom: safe.bottom, lift: q.lift).home.spot; #expect(q.text.maxY <= s.height - safe.bottom - 70 && q.text.minY <= p.text.minY && !q.text.intersects(q.sky), "\(s) \(need)"); #expect(q.sky.contains(h), "\(s) \(need)"); #expect(q.text.height >= min(need, p.text.height), "\(s) \(need)") }
        }
    }
    @Test func greetingsAtEveryHour() { for h in 0..<168 { #expect(!Greeting.all(Date(timeIntervalSinceReferenceDate: Double(h) * 3600)).isEmpty) } }
    @Test func problemsInPlainWords() { #expect(Tab.reason(NSURLErrorCannotFindHost, "a.org") == "There is no site at a.org."); #expect(Tab.reason(-9999, "a.org") == "a.org could not be opened.") }
}

@MainActor @Suite struct Space {
    private let seats = Seats(size: CGSize(width: 402, height: 874), top: 62, bottom: 34)
    private func home() -> Galaxy { let g = Galaxy(); g.goal = seats.home; g.settle(); g.step(0.008, calm: false); return g }

    /// Nobody touches it: it slows down, stands still, and is awake again as soon as something wants it.
    @Test func itSleepsAndWakes() {
        let g = home(); var woken = 0; g.stir = { woken += 1 }; for _ in 0..<600 { g.step(1 / 60, calm: false) }; #expect(!g.asleep && g.steady); let a = g.spot([60, 0, 0]).at
        for _ in 0..<60 { g.step(1 / 60, calm: false) }; #expect(abs(g.spot([60, 0, 0]).at.x - a.x) + abs(g.spot([60, 0, 0]).at.y - a.y) > 0.2)
        g.drowsy = true; for _ in 0..<900 { g.step(1 / 60, calm: false) }; #expect(g.asleep); let b = g.spot([60, 0, 0]).at; for _ in 0..<60 { g.step(1 / 60, calm: false) }; #expect(abs(g.spot([60, 0, 0]).at.x - b.x) < 0.05)
        g.goal = seats.typing; #expect(woken == 1 && !g.asleep); g.goal = seats.typing; #expect(woken == 1); g.ring(); #expect(woken == 2)
        let s = home(); s.drowsy = true; for _ in 0..<900 { s.step(1 / 60, calm: false) }; s.hurry = 2; #expect(!s.asleep)
    }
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
        let all = [seats.hello, seats.engine, seats.arms, seats.lock, seats.look]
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

/// Pages that go through Tor don't get around it.
@MainActor @Suite struct ThroughTor {
    @Test func whatIsYourOwn() {
        for h in ["localhost", "a.localhost", "printer.local", "127.0.0.1", "0.0.0.0", "10.0.0.1", "192.168.1.1", "169.254.1.1", "172.16.0.1", "172.31.9.9", "[::1]", "[::ffff:7f00:1]", "[fd00::1]", "[fe80::1]"] { #expect(Reach.own(h), "\(h)") }
        for h in ["example.com", "11.0.0.1", "172.15.0.1", "172.32.0.1", "192.169.1.1", "8.8.8.8", "[2001:db8::7]", "10.example.com", "local.example.com", "localhost.example.com", "fd.example.com"] { #expect(!Reach.own(h), "\(h)") }
    }
    /// Without these rules no page loads through Tor at all, so they have to be right. WebKit itself says what they stop.
    @Test func theRulesStopYourOwnNetwork() async throws {
        let list = try #require(try await WKContentRuleListStore.default().compileContentRuleList(forIdentifier: "tor-test", encodedContentRuleList: Onion.rules)); defer { Task { try? await WKContentRuleListStore.default().removeContentRuleList(forIdentifier: "tor-test") } }
        #expect(!list.identifier.isEmpty)
        let all = try #require(JSONSerialization.jsonObject(with: Data(Onion.rules.utf8)) as? [[String: [String: Any]]]), filters = all.filter { $0["trigger"]?["resource-type"] == nil }.compactMap { $0["trigger"]?["url-filter"] as? String }
        func stops(_ u: String) -> Bool { filters.contains { u.range(of: $0, options: [.regularExpression, .caseInsensitive]) != nil } }
        for u in ["http://127.0.0.1:631/", "ws://192.168.0.74:45679/ws", "https://me:pw@10.0.0.1/", "http://172.20.1.1/", "http://[::1]/", "http://[fe80::1]/", "http://localhost/", "http://localhost:80/", "http://a.localhost/", "http://printer.local/x"] { #expect(stops(u), "\(u)") }
        for u in ["https://example.com/", "https://example.com/http://127.0.0.1/", "https://example.com/?a=@10.0.0.1/", "https://example.com/@localhost/", "http://172.32.0.1/", "https://10.example.com/", "https://localhost.example.com/", "https://local.example.com/", "http://[2001:db8::7]/", "http://203.0.113.7/"] { #expect(!stops(u), "\(u)") }
    }
    @Test func onlyTorTabsAreHardened() {
        #expect(Tab.settings(true, tor: false).defaultWebpagePreferences.isLockdownModeEnabled == false)
        #expect(Tab.settings(false).defaultWebpagePreferences.isLockdownModeEnabled == false)
        let p = WKWebpagePreferences(); Onion.harden(p); #expect(p.isLockdownModeEnabled)
    }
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
    /// The stars gather as far as you pull, close into a line, the line runs while the page loads, and then everything is still.
    @Test func theRingMovesAndRests() async {
        let r = Ring(), t = Tab(url: URL(string: "https://a.org")!), room = Ring.Room(size: CGSize(width: 402, height: 874), top: 62, island: CGRect(x: 138, y: 14, width: 126, height: 37)); t.atHome = false; var now = 100.0, p = Ring.Picture()
        func run(_ s: Double, _ need: Ring.Need? = nil) async { for _ in 0..<Int(s * 120) { now += 1 / 120.0; p = r.step(now, t, true, room, need); await Task.yield() } }
        await run(0.1); #expect(!p.on)
        // The sky follows your finger exactly, and there is no line yet.
        t.pull(20, true); await run(0.3); #expect(p.on && p.edge > 20 && p.edge < 82); #expect(abs(p.now.x - 20 / 74) < 0.01); #expect(p.line.z < 0.01); let early = p.edge
        t.pull(70, true); await run(0.3); #expect(p.edge > early + 50 && p.edge < 62 + 70); #expect(p.now.y < 0.01 && p.line.z < 0.01)
        // Far enough: the line is closed. Back a little: it goes away again.
        t.pull(Tab.need + 4, true); await run(0.4); #expect(p.now.x == 1 && p.now.y > 0.98); #expect(p.line.y == 1 && p.line.z > 0.95)
        t.pull(50, true); await run(0.6); #expect(p.line.z < 0.02 && p.now.y < 0.01)
        // Let go: the sky closes, and the line has a head and a tail until the page is there.
        t.pull(Tab.need + 4, true); await run(0.4); t.loading = true; t.progress = 0.5; t.pull(Tab.need, false); t.pull(0, false); await run(1.4); #expect(p.edge == 0); #expect(p.line.y > 0.3 && p.line.y < 0.9 && p.line.z > 0.95 && p.now.w < 0.01)
        let head = p.line.x; await run(0.1); #expect(p.line.x != head)
        t.loading = false; t.progress = 1; await run(0.45); #expect(p.line.y == 1); await run(2.5); #expect(!p.on && !t.spun && !r.busy)
        // Words open the island downwards, as wide as they are, and it closes again.
        let n = Ring.Need(half: Ring.half(120), tall: 34); await run(1.2, n); #expect(abs(Double(p.body.z) - Ring.half(120)) < 1); #expect(abs(p.body.y - p.body.w - 14) < 0.5); #expect(p.body.y + p.body.w > 51 + 33)
        // What stood in it goes first, so for a moment it stays as it is.
        let full = p.body.z; await run(0.05); #expect(abs(p.body.z - full) < 0.5); await run(2); #expect(!p.on && !r.busy)
        // Under your finger it gets a little larger. That is all.
        r.touch(); await run(0.5); #expect(p.on && p.body.z > 65 && p.body.z < 68); r.leave(); await run(1); #expect(!p.on)
    }
    /// The numbers run up to the real ones, the line runs faster on a faster connection, and closes when it is done. The results stay.
    @Test func theSpeedTestRunsInIt() async {
        let r = Ring(), t = Tab(url: URL(string: "https://a.org")!), room = Ring.Room(size: CGSize(width: 402, height: 874), top: 62, island: CGRect(x: 138, y: 14, width: 126, height: 37)); t.atHome = false; var now = 100.0, p = Ring.Picture(), most: Float = 0
        let need = Ring.Need(half: 187, tall: 124); func run(_ s: Double, _ x: Ring.Rush?) async { most = 0; for _ in 0..<Int(s * 120) { now += 1 / 120.0; p = r.step(now, t, true, room, x == nil ? nil : need, x); most = max(most, p.line.w); await Task.yield() } }
        func turns(_ x: Ring.Rush) async -> Float { await run(1.5, x); let a = p.line.x; await run(0.25, x); return (p.line.x - a + 1).truncatingRemainder(dividingBy: 1) }
        let slow = await turns(.init(hurry: 0.2, way: 1, down: 5)), quick = await turns(.init(hurry: 2, way: 1, down: 348)); #expect(p.on && quick > slow * 1.5); #expect(abs(p.body.z - 190) < 1.5)
        await run(1, .init(hurry: 2, way: 1, down: 348)); #expect(r.down.text == "348" && p.rush.z > 0.9)
        await run(3, .init(hurry: 1.5, way: -1, down: 348, up: 94)); #expect(r.up.text == "94")
        // Done: it closes with a flash, the stars go out, and every number stays.
        await run(4, .init(hurry: 0, way: 0, down: 348, up: 94)); #expect(p.line.y == 1 && most > 0.9 && p.rush.z < 0.1); #expect(r.down.text == "348" && r.up.text == "94")
        await run(2, nil); #expect(!p.on && !r.busy)
        // A second test begins at zero.
        await run(0.02, .init(hurry: 0, way: 1)); #expect(r.down.text == "0" && r.up.text == "0")
    }
    /// A phone without an island gets a small ring of its own while you pull, and nothing at any other time.
    @Test func withoutAnIsland() async {
        let r = Ring(), t = Tab(url: URL(string: "https://a.org")!), room = Ring.Room(size: CGSize(width: 390, height: 844), top: 47, island: nil); t.atHome = false; var now = 100.0, p = Ring.Picture()
        func run(_ s: Double) async { for _ in 0..<Int(s * 120) { now += 1 / 120.0; p = r.step(now, t, true, room); await Task.yield() } }
        t.pull(Tab.need + 4, true); await run(0.4); #expect(p.on && !p.island && p.line.y == 1); #expect(p.body.y > 47 && p.body.y + p.body.w < p.edge)
        t.pull(20, true); t.pull(0, false); await run(1); #expect(!p.on)
        t.loading = true; t.progress = 0.4; await run(1); #expect(p.line.z < 0.01)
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
    /// The bar gets small exactly as far as you scroll, comes back the same way, and is whole at the top.
    @Test func theBarFollowsThePage() {
        let far = Tab.shrink; func run(_ t: CGFloat, _ d: CGFloat, _ y: CGFloat) -> CGFloat { Tab.tight(t, moved: d, at: y) }
        #expect(run(0, far / 2, 500) == 0.5); #expect(run(0.5, far / 4, 500) == 0.75); #expect(run(0.75, far, 900) == 1); #expect(run(1, -far / 2, 800) == 0.5); #expect(run(0.5, -far, 700) == 0)
        // At the top it is whole, also when you pull the page further down.
        #expect(run(1, -4, 8) == 0); #expect(run(1, -4, -60) == 0); #expect(run(0, 8, 8) == 0); #expect(run(1, -4, 8 + far / 2) == 0.5)
        let t = Tab(); t.small = true; #expect(t.tight == 1 && t.small); t.small = false; #expect(t.tight == 0 && !t.small)
    }
}

/// What VoiceOver finds: nothing you can't see, and nothing without a name.
@MainActor @Suite struct VoiceOver {
    private func names(_ v: some View) async -> [String] {
        // SwiftUI only makes this list while somebody asks for it.
        if let f = dlsym(dlopen("/usr/lib/libAccessibility.dylib", RTLD_NOW), "_AXSApplicationAccessibilitySetEnabled") { unsafeBitCast(f, to: (@convention(c) (Int32) -> Void).self)(1) }
        let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 400)); w.rootViewController = UIHostingController(rootView: v); w.isHidden = false; w.layoutIfNeeded(); defer { w.isHidden = true }
        var out: [String] = []
        func walk(_ o: NSObject, _ n: Int = 0) {
            guard n < 40, !o.accessibilityElementsHidden else { return }
            if o.isAccessibilityElement { out.append(o.accessibilityLabel ?? "?"); return }
            if let e = o.accessibilityElements, !e.isEmpty { e.forEach { if let x = $0 as? NSObject { walk(x, n + 1) } } } else if let v = o as? UIView { v.subviews.forEach { walk($0, n + 1) } }
        }
        for _ in 0..<20 where out.isEmpty { try? await Task.sleep(for: .milliseconds(100)); walk(w) }
        return out
    }
    @Test func hiddenStaysHidden() async {
        let bar = HStack { Button("Back") {}.plate().veiled(false); Text("3").accessibilityHidden(true); Button("Reload") {}.veiled(true); Button("Menu") {} }
        #expect(await names(bar.veiled(false)) == ["Back", "Menu"])
    }
}

/// What is new in 1.2 for every day.
@MainActor @Suite(.serialized) struct Everyday {
    private func file() -> URL { let u = URL.temporaryDirectory.appending(path: UUID().uuidString); try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true); return u.appending(path: "tabs.json") }
    private func browser(_ f: URL?) -> Browser { Browser(prefs: Prefs(UserDefaults(suiteName: UUID().uuidString)!), history: History(file: nil), file: f) }

    @Test(arguments: [("youtube.com/@name", "https://youtube.com/@name"), ("www.youtube.com/@name/videos", "https://www.youtube.com/@name/videos"), ("mastodon.social/@me?x=a@b", "https://mastodon.social/@me?x=a@b"), ("example.com?mail=a@b.com", "https://example.com?mail=a@b.com")])
    func pagesWithAnAt(_ typed: String, _ to: String) { #expect(Address.site(typed)?.absoluteString == to) }
    @Test(arguments: ["a@b.com", "a@b.com/x", "@name", "@name/x", "user@localhost:80"]) func mailIsNoPage(_ t: String) { #expect(Address.site(t) == nil) }

    @Test func aPageThatKeepsCrashingStops() {
        let t = Tab(), d = Date.now
        #expect(!t.broke(at: d)); #expect(!t.broke(at: d + 10)); #expect(t.broke(at: d + 20))
        // Now and then is not all the time.
        let u = Tab(); for i in 0..<9 { #expect(!u.broke(at: d + Double(i) * 45)) }
        t.reload(); #expect(!t.broke(at: d + 21))
    }

    @Test func onlyNormalTabsLeaveAWay() async throws {
        let f = file(), folder = f.deletingLastPathComponent().appending(path: "Trails"), b = browser(f)
        func ways() -> [String] { (try? FileManager.default.contentsOfDirectory(atPath: folder.path())) ?? [] }
        let page = URL(string: "data:text/html,<p>hello")!, n = b.newTab(url: URL(string: "https://localhost:1/")!), p = b.newTab(private: true, url: page)
        n.adopt(Tab.settings(false)); p.adopt(Tab.settings(true))
        #expect(p.trail == nil); #expect(n.trail != nil)
        b.track(p); b.track(n); b.save(now: true); #expect(ways() == [n.id.uuidString])
        #expect(try folder.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
        // Deleted with your history, and not written again by the page that is still open.
        b.forgetHistory(); b.save(now: true); #expect(ways().isEmpty); #expect(n.trail == nil)
        n.drop(); n.adopt(Tab.settings(false)); b.track(n); b.save(now: true); #expect(ways().count == 1)
        b.close(n); b.save(now: true); #expect(ways().isEmpty)
    }

    @Test func theWeekEndsOnSunday() {
        var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "Europe/Stockholm")!
        let sat = c.date(from: DateComponents(year: 2027, month: 1, day: 2, hour: 12))!, at = Weekly.next(after: sat, c)
        #expect(c.dateComponents([.year, .month, .day, .hour, .weekday], from: at) == DateComponents(year: 2027, month: 1, day: 3, hour: 18, weekday: 1))
        #expect(Weekly.next(after: at, c).timeIntervalSince(at) == 7 * 86400)
        #expect(Weekly.words(0) == nil); #expect(Weekly.words(1)?.0 == "1 ad or tracker blocked")
        let p = Prefs(UserDefaults(suiteName: UUID().uuidString)!), now = Date.now
        p.count(5, at: now.addingTimeInterval(-6 * 86400)); p.count(7, at: now)
        #expect(p.week == 12); #expect(p.days().map(\.count) == [5, 0, 0, 0, 0, 0, 7])
        // On a later Sunday the oldest days no longer count.
        #expect(p.week(now.addingTimeInterval(2 * 86400)) == 7); #expect(p.week(now.addingTimeInterval(8 * 86400)) == 0)
    }

    @Test func askingForARatingWaits() {
        let d = UserDefaults(suiteName: UUID().uuidString)!, p = Prefs(d), now = Date.now; p.introduced = true
        for i in 0..<5 { #expect(!p.mayAsk("1.2.0", now: now + Double(i) * 86400)); p.here(now + Double(i) * 86400); p.here(now + Double(i) * 86400) }
        #expect(p.used == 5); #expect(!p.mayAsk("1.2.0", now: now + 5 * 86400)); #expect(p.mayAsk("1.2.0", now: now + 8 * 86400))
        p.rated = "1.2.0"; #expect(!p.mayAsk("1.2.0", now: now + 90 * 86400)); #expect(p.mayAsk("1.3.0", now: now + 90 * 86400))
        #expect(Prefs(d).used == 5)
    }
}

#if HANDLES
@Suite("Handles", .serialized) struct HandleLogic {
    private func fresh(_ w: @escaping Handles.Wire) -> Handles { for k in ["handle.me", "handle.removed", "handle.blocked"] { UserDefaults.standard.removeObject(forKey: k) }; let v = Vault(service: "test.handle"); v.erase(); return Handles(vault: v, wire: w) }
    private nonisolated final class Heard: @unchecked Sendable { nonisolated(unsafe) var all: [(String, String, String, String?)] = [] }

    @Test("What a name can look like") func names() {
        for n in ["nova", "a_b1", "42ab", "aaaaaaaaaaaaaaaaaaaa"] { #expect(Handles.good(n)) }
        for n in ["", "_ab", "ab_", "a__b", "Nova", "a b", "aaaaaaaaaaaaaaaaaaaaa", "é"] { #expect(!Handles.good(n)) }
        #expect(Handles.tidy("@Maja Lind-Å!") == "majalind"); #expect(Handles.tidy("n\u{FF21}o") == "no")
    }
    @Test("Whose page it is") func pages() {
        func who(_ s: String) -> String? { Handles.whose(URL(string: s)) }
        #expect(who("https://aphelionbrowser.com/nova") == "nova"); #expect(who("https://aphelionbrowser.com/@Nova/") == "nova"); #expect(who("https://www.aphelionbrowser.com/%40nova?x=1#y") == "nova")
        for u in ["https://aphelionbrowser.com/", "https://aphelionbrowser.com/privacy", "https://aphelionbrowser.com/report#nova", "https://aphelionbrowser.com/get/mac", "https://aphelionbrowser.com.evil.example/nova", "https://example.com/nova"] { #expect(who(u) == nil, "\(u)") }
    }
    @Test("The code reads the same however you type it") func codes() {
        let s = Secret(); #expect(s.key.count == 64); #expect(s.code.count == 20); #expect(Secret() != s)
        #expect(Secret.typed(Secret.spaced(s.code).lowercased()) == s.code); #expect(Secret.typed("oil0 abcd") == "0110ABCD"); #expect(Secret.spaced("7K3M9QX2TDW") == "7K3M9-QX2TD-W"); #expect(Secret.spaced("") == "")
    }
    @Test("The server hears a name, a key and a code, and nothing else") func little() async throws {
        let heard = Heard(), h = fresh { how, path, body, key in heard.all.append((how, path, String(data: body ?? Data(), encoding: .utf8)!, key)); return (200, Data(#"{"no":7,"name":"maja","invited":0,"joined":"2026-12"}"#.utf8)) }
        try await h.take("maja"); #expect(h.me == .init(name: "maja", no: 7)); let sent = try JSONDecoder().decode([String: String].self, from: Data(heard.all[0].2.utf8))
        #expect(Set(sent.keys) == ["name", "key", "code"]); #expect(Secret.spaced(sent["code"]!) == h.code); #expect(heard.all.count == 1)
        await h.refresh(); #expect(heard.all.last?.3 == sent["key"]); try await h.erase(); #expect(h.me == nil && h.code == nil)
        // Without a name nobody is asked anything.
        let n = heard.all.count; await h.refresh(); #expect(heard.all.count == n)
    }
    @Test("A lost answer doesn’t lose the name") func lost() async throws {
        let heard = Heard(), h = fresh { how, path, body, key in
            heard.all.append((how, path, String(data: body ?? Data(), encoding: .utf8)!, key)); let n = heard.all.count
            return n == 1 ? nil : n == 2 ? (409, Data(#"{"error":"have"}"#.utf8)) : (200, Data(#"{"no":9,"name":"maja"}"#.utf8))
        }
        await #expect(throws: Handles.Trouble.away) { try await h.take("maja") }; let code = h.code; #expect(code != nil)
        try await h.take("maja"); #expect(h.me?.no == 9); #expect(h.code == code); try await h.erase()
    }
    @Test("A name that is taken leaves nothing behind, and a removed one says why") func gone() async throws {
        let h = fresh { _, _, _, _ in (409, Data(#"{"error":"taken","rude":true}"#.utf8)) }
        await #expect(throws: Handles.Trouble.rude) { try await h.take("maja") }; #expect(h.code == nil)
        let heard = Heard(), r = fresh { how, path, _, key in heard.all.append((how, path, "", key)); return heard.all.count == 1 ? (200, Data(#"{"no":9,"name":"maja"}"#.utf8)) : (401, Data(#"{"error":"key","removed":{"name":"maja","why":"Rude."}}"#.utf8)) }
        try await r.take("maja"); await r.refresh(); #expect(r.me == nil && r.code == nil); #expect(r.removed == .init(name: "maja", why: "Rude.")); r.understood(); #expect(r.removed == nil)
    }
    @Test("Blocking stays on this iPhone") func blocking() { let h = fresh { _, _, _, _ in Issue.record("nobody should be asked"); return nil }; h.block("nova"); h.block("nova"); #expect(h.blocked == ["nova"]); #expect(h.blocks("nova")); h.block("nova", false); #expect(!h.blocks("nova")) }
}
#endif
