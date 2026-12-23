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
        init(name: String, file: URL) { self.name = name; self.file = file }
    }
    static let shared = Downloads()
    private(set) var items: [Item] = []
    @ObservationIgnored var started: (() -> Void)?
    static let folder = URL.documentsDirectory

    func look() {
        let keys: Set<URLResourceKey> = [.fileSizeKey, .contentModificationDateKey, .isDirectoryKey]
        let found = ((try? FileManager.default.contentsOfDirectory(at: Self.folder, includingPropertiesForKeys: Array(keys), options: .skipsHiddenFiles)) ?? []).compactMap { u -> Item? in
            guard let v = try? u.resourceValues(forKeys: keys), v.isDirectory != true else { return nil }
            let i = Item(name: u.lastPathComponent, file: u); i.state = .done; i.size = Int64(v.fileSize ?? 0); i.date = v.contentModificationDate ?? .now; return i
        }
        let busy = items.filter { $0.state == .running }, names = Set(busy.map(\.name))
        items = busy + found.filter { !names.contains($0.name) }.sorted { $0.date > $1.date }
    }
    func take(_ d: WKDownload) { d.delegate = self }
    func remove(_ i: Item) { i.work?.cancel { _ in }; try? FileManager.default.removeItem(at: i.file); items.removeAll { $0 === i } }

    /// "photo.jpg", or "photo 2.jpg" when there already is one.
    static func free(_ name: String, in folder: URL) -> URL {
        let clean = name.replacingOccurrences(of: "/", with: "-").trimmingCharacters(in: CharacterSet(charactersIn: ". ")), u = URL(filePath: clean.isEmpty ? "Download" : clean), ext = u.pathExtension, base = u.deletingPathExtension().lastPathComponent
        var out = folder.appending(path: u.lastPathComponent), n = 2
        while FileManager.default.fileExists(atPath: out.path()) || FileManager.default.fileExists(atPath: out.path(percentEncoded: false)) { out = folder.appending(path: ext.isEmpty ? "\(base) \(n)" : "\(base) \(n).\(ext)"); n += 1 }
        return out
    }
    func download(_ d: WKDownload, decideDestinationUsing r: URLResponse, suggestedFilename n: String) async -> URL? {
        let u = Self.free(n, in: Self.folder), i = Item(name: u.lastPathComponent, file: u)
        i.work = d
        i.watch = d.progress.observe(\.fractionCompleted) { [weak i] p, _ in let f = p.fractionCompleted; Task { @MainActor in i?.part = f } }
        items.insert(i, at: 0); started?()
        return u
    }
    func downloadDidFinish(_ d: WKDownload) {
        guard let i = items.first(where: { $0.work === d }) else { return }
        i.state = .done; i.size = Int64((try? i.file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0); i.work = nil; i.watch = nil; Feel.touch()
    }
    func download(_ d: WKDownload, didFailWithError e: any Error, resumeData: Data?) { if let i = items.first(where: { $0.work === d }) { i.state = .failed; i.work = nil; i.watch = nil } }
}
