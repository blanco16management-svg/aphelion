import Foundation
import CryptoKit

/// The block lists. They come with the app, and newer ones come from Aphelion's website: asked for once a day at most, without cookies, and without saying who asks.
/// A list that is damaged, half there or strange is thrown away, and the ones before go on working.
nonisolated struct Lists: Sendable {
    let folder: URL, root: URL
    static let names = ["ads.json", "trackers.json", "hide.json", "hosts.txt"]
    static let shared = Lists(folder: Files.home.appending(path: "lists"), root: home)
    private static let home: URL = {
        #if DEBUG
        if let u = UserDefaults.standard.string(forKey: "aphelion.lists").flatMap(URL.init(string:)) { return u }
        #endif
        return URL(string: "https://aphelionbrowser.com/lists/")!
    }()

    struct News: Codable { struct One: Codable { let file: String, sha256: String, size: Int }; let version: String, files: [String: One] }

    /// Versions are days, like 2026-12-23, so the later one is the newer one.
    static func isVersion(_ v: String) -> Bool { v.wholeMatch(of: #/\d{4}-\d\d-\d\d/#) != nil }
    static let built = Bundle.main.url(forResource: "rules-version", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) }?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    /// The newest that is whole.
    var version: String { fetched.last { $0 > Self.built } ?? Self.built }
    private var fetched: [String] { ((try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []).filter(Self.isVersion).sorted() }
    func file(_ name: String, _ v: String) -> URL? {
        v == Self.built ? Bundle.main.url(forResource: name, withExtension: nil) : folder.appending(path: v).appending(path: name)
    }
    /// Those that came with the app, and the newest, are enough.
    func tidy() { let keep = version; for v in fetched where v != keep { try? FileManager.default.removeItem(at: folder.appending(path: v)) } }
    /// WebKit didn't want it.
    func refuse(_ v: String) { guard v != Self.built else { return }; try? FileManager.default.removeItem(at: folder.appending(path: v)); UserDefaults.standard.set(v, forKey: "lists.refused") }

    private static let line: URLSession = {
        let c = URLSessionConfiguration.ephemeral; c.httpCookieStorage = nil; c.httpShouldSetCookies = false; c.urlCache = nil; c.allowsConstrainedNetworkAccess = false; c.timeoutIntervalForRequest = 20; c.timeoutIntervalForResource = 180
        c.httpAdditionalHeaders = ["User-Agent": "Aphelion", "Accept-Language": "en"]; return URLSession(configuration: c)
    }()
    private func get(_ name: String, most: Int) async -> Data? {
        guard let u = URL(string: name, relativeTo: root), let (d, r) = try? await Self.line.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200, d.count <= most else { return nil }; return d
    }
    /// Newer ones, if there are any. True when they are on the phone, whole.
    @concurrent func look() async -> Bool {
        guard let d = await get("version.json", most: 20_000), let n = try? JSONDecoder().decode(News.self, from: d), Self.isVersion(n.version), n.version > version, n.version != UserDefaults.standard.string(forKey: "lists.refused") else { return false }
        let half = folder.appending(path: "half"), files = FileManager.default; try? files.removeItem(at: half); try? files.createDirectory(at: half, withIntermediateDirectories: true); defer { try? files.removeItem(at: half) }
        for name in Self.names {
            guard let o = n.files[name], o.file.wholeMatch(of: #/[\w.-]+/#) != nil, let d = await get(o.file, most: 6_000_000), let out = Self.open(d, o, like: name), (try? out.write(to: half.appending(path: name))) != nil else { return false }
        }
        // They can always be fetched again, so they don't belong in the phone's backup.
        var all = folder, no = URLResourceValues(); no.isExcludedFromBackup = true; try? all.setResourceValues(no)
        let end = folder.appending(path: n.version); try? files.removeItem(at: end); return (try? files.moveItem(at: half, to: end)) != nil
    }
    /// Unpacks a file, and says no when it isn't what it should be.
    static func open(_ d: Data, _ o: News.One, like name: String) -> Data? {
        guard SHA256.hash(data: d).map({ String(format: "%02x", $0) }).joined() == o.sha256.lowercased(), o.size > 0, o.size < 20_000_000, let out = try? (d as NSData).decompressed(using: .zlib) as Data, out.count == o.size else { return nil }
        // Half as long as the one in the app is not a block list any more.
        if let u = Bundle.main.url(forResource: name, withExtension: nil), let now = try? u.resourceValues(forKeys: [.fileSizeKey]).fileSize, out.count < now / 2 { return nil }
        guard name.hasSuffix(".json") else { return out }
        // It may stop things and hide things. It may never send you somewhere else.
        guard out.first == UInt8(ascii: "["), out.last == UInt8(ascii: "]"), !["redirect", "modify-headers", "notify"].contains(where: { out.range(of: Data("\"type\":\"\($0)\"".utf8)) != nil }) else { return nil }
        return out
    }
}
