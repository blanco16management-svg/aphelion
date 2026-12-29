import WebKit

/// Files you saved. They lie in Aphelion's folder in the Files app.
@Observable final class Downloads: NSObject, WKDownloadDelegate {
    @Observable final class Item: Identifiable {
        let id = UUID()
        var name: String
        var file: URL
        var part = 0.0
        var state = State.running
        var size: Int64 = 0
        var date = Date.now
        enum State { case running, done, failed }
        @ObservationIgnored var watch: NSKeyValueObservation?
        @ObservationIgnored var work: WKDownload?
        /// Where it came from, and how to go on where it stopped.
        @ObservationIgnored fileprivate var origin: Origin?
        @ObservationIgnored fileprivate var request: URLRequest?
        @ObservationIgnored fileprivate var rest: Data?
        @ObservationIgnored fileprivate var carrier: WKWebView?
        init(name: String, file: URL) { self.name = name; self.file = file }
    }
    /// Which tabs' logins it was made with. A private one is never tried again in any other way.
    fileprivate struct Origin { let isPrivate: Bool; weak var store: WKWebsiteDataStore? }
    static let shared = Downloads()
    private(set) var items: [Item] = []
    @ObservationIgnored var started: (() -> Void)?
    static let folder = URL.documentsDirectory
    /// Files that are not whole yet. If the app was closed in the middle of one, half a file must not look like a whole one.
    @ObservationIgnored private var halves: [String] { didSet { UserDefaults.standard.set(halves, forKey: "halves") } }
    @ObservationIgnored private var origins: [ObjectIdentifier: Origin] = [:]
    override init() {
        halves = UserDefaults.standard.stringArray(forKey: "halves") ?? []; super.init()
        for n in halves { try? FileManager.default.removeItem(at: Self.folder.appending(path: n)) }
        halves = []
    }

    func look() {
        let keys: Set<URLResourceKey> = [.fileSizeKey, .contentModificationDateKey, .isDirectoryKey]
        let found = ((try? FileManager.default.contentsOfDirectory(at: Self.folder, includingPropertiesForKeys: Array(keys), options: .skipsHiddenFiles)) ?? []).compactMap { u -> Item? in
            guard let v = try? u.resourceValues(forKeys: keys), v.isDirectory != true else { return nil }
            let i = Item(name: u.lastPathComponent, file: u); i.state = .done; i.size = Int64(v.fileSize ?? 0); i.date = v.contentModificationDate ?? .now; return i
        }
        let busy = items.filter { $0.state != .done }, names = Set(busy.map(\.name))
        items = busy + found.filter { !names.contains($0.name) }.sorted { $0.date > $1.date }
    }
    func take(_ d: WKDownload, from w: WKWebView, _ isPrivate: Bool) { d.delegate = self; origins[ObjectIdentifier(d)] = Origin(isPrivate: isPrivate, store: w.configuration.websiteDataStore) }
    /// A download that did not finish, once more. If the site allows it, it goes on where it stopped.
    func again(_ i: Item) {
        guard i.state == .failed, i.work == nil, let o = i.origin else { return }
        // The private tabs it came from are gone, and their connection with them.
        guard let store = o.isPrivate ? o.store.flatMap({ $0 === Browser.store ? $0 : nil }) : .default(), i.rest != nil || i.request != nil else { return }
        let c = WKWebViewConfiguration(); c.websiteDataStore = store
        let w = WKWebView(frame: .zero, configuration: c), rest = i.rest
        i.carrier = w; i.rest = nil; i.state = .running; i.part = 0
        let go = { [weak self, weak i] (d: WKDownload) in guard let self, let i, i.state == .running, items.contains(where: { $0 === i }) else { d.cancel { _ in }; return }; d.delegate = self; follow(d, i) }
        if let rest { w.resumeDownload(fromResumeData: rest, completionHandler: go) } else if let q = i.request { drop(i); w.startDownload(using: q, completionHandler: go) }
    }
    /// Whether there is still a way to it.
    func canTry(_ i: Item) -> Bool { i.state == .failed && (i.rest != nil || i.request != nil) && (i.origin.map { !$0.isPrivate || $0.store != nil && $0.store === Browser.store } ?? false) }
    /// The private tabs are closed: what did not finish there leaves no name behind.
    func forgetPrivate() { for i in items where i.state != .done && i.origin?.isPrivate == true { remove(i) } }
    private func follow(_ d: WKDownload, _ i: Item) {
        i.work = d; i.watch = d.progress.observe(\.fractionCompleted) { [weak i] p, _ in let f = p.fractionCompleted; Task { @MainActor in i?.part = f } }
    }
    private func drop(_ i: Item) { try? FileManager.default.removeItem(at: i.file) }
    func remove(_ i: Item) { i.work?.cancel { _ in }; halves.removeAll { $0 == i.name }; try? FileManager.default.removeItem(at: i.file); items.removeAll { $0 === i } }

    /// "photo.jpg", or "photo 2.jpg" when there already is one.
    static func free(_ name: String, in folder: URL) -> URL {
        let clean = name.replacingOccurrences(of: "/", with: "-").trimmingCharacters(in: CharacterSet(charactersIn: ". ")), u = URL(filePath: clean.isEmpty ? "Download" : clean), ext = u.pathExtension, base = u.deletingPathExtension().lastPathComponent
        var out = folder.appending(path: u.lastPathComponent), n = 2
        while FileManager.default.fileExists(atPath: out.path()) || FileManager.default.fileExists(atPath: out.path(percentEncoded: false)) { out = folder.appending(path: ext.isEmpty ? "\(base) \(n)" : "\(base) \(n).\(ext)"); n += 1 }
        return out
    }
    func download(_ d: WKDownload, decideDestinationUsing r: URLResponse, suggestedFilename n: String) async -> URL? {
        // The second time it has its place already.
        if let i = items.first(where: { $0.work === d }) { drop(i); return i.file }
        let u = Self.free(n, in: Self.folder), i = Item(name: u.lastPathComponent, file: u)
        i.origin = origins.removeValue(forKey: ObjectIdentifier(d))
        // What you sent along, like a form, is not sent a second time by itself.
        if let q = d.originalRequest, (q.httpMethod ?? "GET") == "GET", ["http", "https"].contains(q.url?.scheme ?? "") { i.request = q }
        follow(d, i); halves.append(i.name)
        items.insert(i, at: 0); started?()
        return u
    }
    func downloadDidFinish(_ d: WKDownload) {
        guard let i = items.first(where: { $0.work === d }) else { return }
        i.state = .done; i.size = Int64((try? i.file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0); i.work = nil; i.watch = nil; i.carrier = nil; i.rest = nil; halves.removeAll { $0 == i.name }; Feel.touch()
    }
    func download(_ d: WKDownload, didFailWithError e: any Error, resumeData: Data?) {
        origins[ObjectIdentifier(d)] = nil
        guard let i = items.first(where: { $0.work === d }) else { return }
        i.state = .failed; i.work = nil; i.watch = nil; i.carrier = nil; i.rest = resumeData
        if resumeData == nil { drop(i) }
    }
}
