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
    var lock: Bool { didSet { d.set(lock, forKey: "lock") } }
    /// Private tabs close when you leave the app.
    var brief: Bool { didSet { d.set(brief, forKey: "brief") } }
    var greeting: Bool { didSet { d.set(greeting, forKey: "greeting") } }
    var introduced: Bool { didSet { d.set(introduced, forKey: "introduced") } }
    /// Sites where nothing is blocked.
    var open: Set<String> { didSet { d.set(Array(open), forKey: "open") } }
    var favorites: [Favorite] { didSet { d.set(try? JSONEncoder().encode(favorites), forKey: "favorites") } }
    /// How much was blocked, by day. Only the last week is kept.
    private(set) var blocked: [String: Int] { didSet { d.set(blocked, forKey: "blocked") } }

    static let known: [Favorite] = [("https://www.youtube.com/", "YouTube"), ("https://open.spotify.com/", "Spotify"), ("https://soundcloud.com/", "SoundCloud"), ("https://claude.ai/", "Claude"), ("https://discord.com/app", "Discord"), ("https://github.com/", "GitHub"), ("https://www.reddit.com/", "Reddit"), ("https://en.wikipedia.org/", "Wikipedia"), ("https://www.instagram.com/", "Instagram"), ("https://x.com/", "X"), ("https://www.netflix.com/", "Netflix"), ("https://mail.google.com/", "Gmail")].map { Favorite(url: URL(string: $0.0)!, title: $0.1) }

    init(_ d: UserDefaults = .standard) {
        self.d = d
        d.register(defaults: ["engine": "Google", "shield": true, "lock": false, "greeting": true])
        engine = d.string(forKey: "engine")!; shield = d.bool(forKey: "shield"); lock = d.bool(forKey: "lock"); greeting = d.bool(forKey: "greeting"); brief = d.bool(forKey: "brief"); introduced = d.bool(forKey: "introduced")
        open = Set(d.stringArray(forKey: "open") ?? []); blocked = d.dictionary(forKey: "blocked") as? [String: Int] ?? [:]
        favorites = d.data(forKey: "favorites").flatMap { try? JSONDecoder().decode([Favorite].self, from: $0) } ?? Array(Self.known.prefix(5))
    }
    static func day(_ d: Date = .now) -> String { d.formatted(.iso8601.year().month().day()) }
    private static func old(_ now: Date) -> String { day(now.addingTimeInterval(-7 * 86400)) }
    func count(_ n: Int, at now: Date = .now) { var b = blocked.filter { $0.key > Self.old(now) }; b[Self.day(now), default: 0] += n; blocked = b }
    var week: Int { let o = Self.old(.now); return blocked.filter { $0.key > o }.values.reduce(0, +) }
    func isFavorite(_ u: URL) -> Bool { favorites.contains { $0.url == u } }
    func toggle(_ u: URL, _ title: String) { if isFavorite(u) { favorites.removeAll { $0.url == u } } else { favorites.append(Favorite(url: u, title: title)) } }
}
