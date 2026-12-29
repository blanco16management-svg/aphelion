import SwiftUI

nonisolated struct Visit: Codable, Sendable, Identifiable, Equatable { var url: URL, title: String, count: Int, last: Date; var id: URL { url } }
nonisolated struct Favorite: Codable, Sendable, Identifiable, Equatable { var url: URL, title: String; var id: URL { url } }

nonisolated enum Files {
    static let home: URL = {
        let u = URL.applicationSupportDirectory.appending(path: "Aphelion"); try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true); return u
    }()
    static func read<T: Decodable>(_ u: URL) -> T? { (try? Data(contentsOf: u)).flatMap { try? JSONDecoder().decode(T.self, from: $0) } }
    /// Away from the main thread. A later one never overtakes an earlier one.
    private static let line = DispatchQueue(label: "se.aphelion.files", qos: .utility)
    static func later<T: Encodable & Sendable>(_ v: T, _ u: URL) { line.async { if let d = try? JSONEncoder().encode(v) { try? d.write(to: u, options: .atomic) } } }
    static func later(_ d: Data, _ u: URL) { line.async { try? d.write(to: u, options: .atomic) } }
    static func gone(_ u: [URL]) { line.async { for u in u { try? FileManager.default.removeItem(at: u) } } }
    static func write<T: Encodable & Sendable>(_ v: T, _ u: URL) { line.sync {}; if let d = try? JSONEncoder().encode(v) { try? d.write(to: u, options: .atomic) } }
}

/// Where you have been. Kept on the phone, and never from private tabs.
@Observable final class History {
    private(set) var visits: [Visit] { didSet { fresh = nil } }
    @ObservationIgnored private let file: URL?
    @ObservationIgnored private let most: Int
    @ObservationIgnored private var saving: Task<Void, Never>?
    /// The visits in the same order, ready to be searched, and everything worked out so far.
    @ObservationIgnored private var fresh: [Key]?
    @ObservationIgnored private var known: [URL: Key] = [:]
    init(file: URL? = Files.home.appending(path: "history.json"), most: Int = 5000) { self.file = file; self.most = most; visits = file.flatMap(Files.read) ?? [] }

    func visit(_ url: URL, _ title: String, at now: Date = .now) {
        guard ["http", "https"].contains(url.scheme ?? "") else { return }
        if let i = visits.firstIndex(where: { $0.url == url }) {
            var v = visits.remove(at: i); v.count += 1; v.last = now; if !title.isEmpty { v.title = title }; visits.insert(v, at: 0)
        } else { visits.insert(Visit(url: url, title: title, count: 1, last: now), at: 0); if visits.count > most { visits.removeLast(visits.count - most) } }
        save()
    }
    func name(_ url: URL, _ title: String) { if !title.isEmpty, let i = visits.firstIndex(where: { $0.url == url }), visits[i].title != title { visits[i].title = title; save() } }
    func remove(_ v: Visit) { visits.removeAll { $0.url == v.url }; save() }
    func remove(since: Date) { visits.removeAll { $0.last >= since }; save(now: true) }
    func remove(before: Date) { if visits.contains(where: { $0.last < before }) { visits.removeAll { $0.last < before }; save(now: true) } }
    /// The newest day first.
    func days(matching q: String = "") -> [(day: Date, visits: [Visit])] {
        let w = Key.Word(q.lowercased()), keys = q.isEmpty ? [] : keys, hits = q.isEmpty ? visits : visits.indices.filter { keys[$0].holds(w) }.map { visits[$0] }
        // Nearly always in order already. The calendar is only asked once for every day.
        var out: [(day: Date, visits: [Visit])] = [], end = Date.distantFuture
        for v in hits.sorted(by: { $0.last > $1.last }) {
            if let d = out.last?.day, v.last >= d, v.last < end { out[out.count - 1].visits.append(v) } else { let d = Calendar.current.dateInterval(of: .day, for: v.last)!; end = d.end; out.append((d.start, [v])) }
        }
        return out
    }
    var keys: [Key] {
        if let fresh { return fresh }
        let k = visits.map { v in if let k = known[v.url], k.title == v.title { return k }; let k = Key(v.url, v.title); known[v.url] = k; return k }
        fresh = k; return k
    }
    /// Does the long part early and away from the main thread, so the first letter you type is as quick as the others.
    func warm() async { if known.isEmpty, !visits.isEmpty { known.merge(await Self.work(visits)) { a, _ in a }; _ = keys } }
    @concurrent private static func work(_ v: [Visit]) async -> [URL: Key] { Dictionary(v.map { ($0.url, Key($0.url, $0.title)) }) { a, _ in a } }

    func save(now: Bool = false) {
        guard let file else { return }
        saving?.cancel()
        if now { Files.write(visits, file); return }
        saving = Task { try? await Task.sleep(for: .seconds(1)); if !Task.isCancelled { Files.later(visits, file) } }
    }
}

/// Settings and favorites.
@Observable final class Prefs {
    @ObservationIgnored private let d: UserDefaults
    var engine: String { didSet { d.set(engine, forKey: "engine") } }
    var shield: Bool { didSet { d.set(shield, forKey: "shield") } }
    /// Also stop what a site itself puts in, not only what it gets from others.
    var strict: Bool { didSet { d.set(strict, forKey: "strict"); Blocker.shared.strict = strict } }
    /// New block lists come by themselves.
    var lists: Bool { didSet { d.set(lists, forKey: "lists") } }
    var lock: Bool { didSet { d.set(lock, forKey: "lock") } }
    /// Private tabs close when you leave the app.
    var brief: Bool { didSet { d.set(brief, forKey: "brief") } }
    /// How many days history is kept, or 0 for as long as you like.
    var keep: Int { didSet { d.set(keep, forKey: "keep") } }
    /// Private tabs go through Tor.
    var tor: Bool { didSet { d.set(tor, forKey: "tor") } }
    /// The colors of the galaxy.
    var tone: Tone { didSet { d.set(tone.rawValue, forKey: "tone"); Galaxy.tone = tone } }
    var greeting: Bool { didSet { d.set(greeting, forKey: "greeting") } }
    /// Which news you have seen.
    var news: Int { didSet { d.set(news, forKey: "news") } }
    var introduced: Bool { didSet { d.set(introduced, forKey: "introduced") } }
    /// Sites where nothing is blocked.
    var open: Set<String> { didSet { d.set(Array(open), forKey: "open") } }
    /// Sites that you want as on a computer, and how large the text is on each site that you changed.
    var desktop: Set<String> { didSet { d.set(Array(desktop), forKey: "desktop") } }
    var sizes: [String: Int] { didSet { d.set(sizes, forKey: "sizes") } }
    var favorites: [Favorite] { didSet { d.set(try? JSONEncoder().encode(favorites), forKey: "favorites") } }
    /// How much was blocked, by day. Only the last week is kept.
    private(set) var blocked: [String: Int] { didSet { d.set(blocked, forKey: "blocked") } }
    /// How much was blocked in all, and since when. Only these two are kept, not what or where.
    private(set) var total: Int { didSet { d.set(total, forKey: "total") } }
    private(set) var since: Date
    /// What lies under the favorites: how much was blocked, and the days until something.
    /// A notification every Sunday with how much was blocked.
    var weekly: Bool { didSet { d.set(weekly, forKey: "weekly") } }
    /// For the question if you would rate Aphelion: how many days you used it, the last of them, and the version it was asked for.
    @ObservationIgnored private(set) var used: Int { didSet { d.set(used, forKey: "used") } }
    @ObservationIgnored private(set) var usedLast: String { didSet { d.set(usedLast, forKey: "used.last") } }
    @ObservationIgnored var rated: String { didSet { d.set(rated, forKey: "rated") } }
    func here(_ now: Date = .now) { let t = Self.day(now); if t != usedLast { usedLast = t; used += 1 } }
    /// A week and five days of using it, and never twice for the same version. iOS itself decides if the question really comes.
    func mayAsk(_ version: String, now: Date = .now) -> Bool { introduced && used >= 5 && now.timeIntervalSince(since) > 7 * 86400 && rated != version }
    var numbers: Bool { didSet { d.set(numbers, forKey: "numbers") } }
    var countdown: Countdown? { didSet { d.set(countdown.flatMap { try? JSONEncoder().encode($0) }, forKey: "countdown") } }

    static let known: [Favorite] = [("https://www.youtube.com/", "YouTube"), ("https://open.spotify.com/", "Spotify"), ("https://soundcloud.com/", "SoundCloud"), ("https://claude.ai/", "Claude"), ("https://discord.com/app", "Discord"), ("https://github.com/", "GitHub"), ("https://www.reddit.com/", "Reddit"), ("https://en.wikipedia.org/", "Wikipedia"), ("https://www.instagram.com/", "Instagram"), ("https://x.com/", "X"), ("https://www.netflix.com/", "Netflix"), ("https://mail.google.com/", "Gmail")].map { Favorite(url: URL(string: $0.0)!, title: $0.1) }

    init(_ d: UserDefaults = .standard) {
        self.d = d
        d.register(defaults: ["engine": "Google", "shield": true, "lists": true, "lock": false, "greeting": true])
        engine = d.string(forKey: "engine")!; shield = d.bool(forKey: "shield"); lists = d.bool(forKey: "lists"); lock = d.bool(forKey: "lock"); greeting = d.bool(forKey: "greeting"); brief = d.bool(forKey: "brief"); introduced = d.bool(forKey: "introduced"); tor = d.bool(forKey: "tor"); news = d.integer(forKey: "news"); strict = d.bool(forKey: "strict"); tone = d.string(forKey: "tone").flatMap(Tone.init) ?? .blue; keep = d.integer(forKey: "keep")
        open = Set(d.stringArray(forKey: "open") ?? []); desktop = Set(d.stringArray(forKey: "desktop") ?? []); sizes = d.dictionary(forKey: "sizes") as? [String: Int] ?? [:]; let days = d.dictionary(forKey: "blocked") as? [String: Int] ?? [:]; blocked = days
        // Who had Aphelion before this was counted starts with the week it still knows.
        if d.object(forKey: "since") == nil { d.set(days.keys.min().flatMap { try? Date($0, strategy: .iso8601.year().month().day()) } ?? Date.now, forKey: "since"); d.set(days.values.reduce(0, +), forKey: "total") }
        since = d.object(forKey: "since") as? Date ?? .now; total = d.integer(forKey: "total"); numbers = d.bool(forKey: "numbers"); weekly = d.bool(forKey: "weekly"); used = d.integer(forKey: "used"); usedLast = d.string(forKey: "used.last") ?? ""; rated = d.string(forKey: "rated") ?? ""; countdown = d.data(forKey: "countdown").flatMap { try? JSONDecoder().decode(Countdown.self, from: $0) }
        favorites = d.data(forKey: "favorites").flatMap { try? JSONDecoder().decode([Favorite].self, from: $0) } ?? Array(Self.known.prefix(5))
        Galaxy.tone = tone
    }
    static func day(_ d: Date = .now) -> String { d.formatted(.iso8601.year().month().day()) }
    private static func old(_ now: Date) -> String { day(now.addingTimeInterval(-7 * 86400)) }
    func count(_ n: Int, at now: Date = .now) { var b = blocked.filter { $0.key > Self.old(now) }; b[Self.day(now), default: 0] += n; blocked = b; total += n }
    var today: Int { blocked[Self.day()] ?? 0 }
    var week: Int { week(.now) }
    /// The seven days that end on this one.
    func week(_ at: Date) -> Int { let o = Self.old(at), t = Self.day(at); return blocked.filter { $0.key > o && $0.key <= t }.values.reduce(0, +) }
    struct Day: Equatable { let date: Date, count: Int }
    func days(_ now: Date = .now) -> [Day] { (0..<7).reversed().map { i in let d = now.addingTimeInterval(Double(-i) * 86400); return Day(date: d, count: blocked[Self.day(d)] ?? 0) } }
    #if DEBUG
    /// For pictures and checks: a week, the oldest day first.
    func pretend(_ week: [Int], total t: Int) { blocked = Dictionary(uniqueKeysWithValues: zip(days(), week).map { (Self.day($0.date), $1) }); total = t; since = days().first?.date ?? since }
    /// What was really counted today becomes yesterday's, and so on. To have a real week for a picture in an hour.
    func older() { blocked = Dictionary(uniqueKeysWithValues: days().dropFirst().map { (Self.day($0.date.addingTimeInterval(-86400)), $0.count) }) }
    #endif
    func isFavorite(_ u: URL) -> Bool { favorites.contains { $0.url == u } }
    func toggle(_ u: URL, _ title: String) { if isFavorite(u) { favorites.removeAll { $0.url == u } } else { favorites.append(Favorite(url: u, title: title)) } }
}
