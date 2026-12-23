import WebKit

/// Blocks ads and trackers with Apple's content rules. WebKit does the matching, so it costs Aphelion nothing while you browse.
final class Blocker {
    static let shared = Blocker()
    private(set) var rules: [WKContentRuleList] = []
    private var work: Task<Void, Never>?

    /// Pages wait for this, so nothing ever loads before blocking works.
    func ready() async {
        if work == nil { work = Task { await self.load() } }
        await work?.value
    }
    private func load() async {
        guard let store = WKContentRuleListStore.default(), let v = Bundle.main.url(forResource: "rules-version", withExtension: "txt").flatMap({ try? String(contentsOf: $0, encoding: .utf8) })?.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        let old = await store.availableIdentifiers() ?? []
        // Right after an update the new rules take a few seconds. Until then the ones from before go on blocking, so no page waits.
        if !old.contains("ads-\(v)") || !old.contains("trackers-\(v)") {
            var before: [WKContentRuleList] = []
            for n in ["ads-", "trackers-"] { if let o = old.last(where: { $0.hasPrefix(n) }), let r = try? await store.contentRuleList(forIdentifier: o) { before.append(r) } }
            if before.count == 2 { rules = before; Task { await self.renew(old, v, store) }; return }
        }
        await renew(old, v, store)
    }
    private func renew(_ old: [String], _ v: String, _ store: WKContentRuleListStore) async {
        async let a = Self.list("ads", v, store), b = Self.list("trackers", v, store)
        let new = await [a, b].compactMap { $0 }; if new.count == 2 || rules.isEmpty { rules = new }
        #if DEBUG
        NSLog("HB rules ready, %d lists", rules.count)
        #endif
        if new.count == 2 { for o in old where !o.hasSuffix(v) { try? await store.removeContentRuleList(forIdentifier: o) } }
    }
    private static func list(_ name: String, _ v: String, _ store: WKContentRuleListStore) async -> WKContentRuleList? {
        let id = "\(name)-\(v)"
        if let r = try? await store.contentRuleList(forIdentifier: id) { return r }
        guard let u = Bundle.main.url(forResource: name, withExtension: "json"), let text = await read(u) else { return nil }
        return try? await store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: text)
    }
    @concurrent private static func read(_ u: URL) async -> String? { try? String(contentsOf: u, encoding: .utf8) }

    func apply(_ on: Bool, to c: WKUserContentController) { c.removeAllContentRuleLists(); if on { rules.forEach(c.add) } }

    // WebKit doesn't say what it blocked, so Aphelion counts failed loads from blocked domains: a real number, but on the low side.
    private lazy var hosts = Hosts(Bundle.main.url(forResource: "hosts", withExtension: "txt").flatMap { try? Data(contentsOf: $0, options: .mappedIfSafe) } ?? Data())
    func count(_ failed: [String]) -> Int { failed.count(where: hosts.contains) }
}

/// Almost 100 000 sorted domains, searched where they lie on disk instead of being read into memory.
struct Hosts {
    let data: Data
    init(_ d: Data) { data = d }
    /// The domain itself, or anything above it.
    func contains(_ host: String) -> Bool {
        var h = Substring(host.lowercased())
        while true {
            if has(Array(h.utf8)) { return true }
            guard let dot = h.firstIndex(of: ".") else { return false }
            h = h[h.index(after: dot)...]
        }
    }
    private func has(_ want: [UInt8]) -> Bool {
        data.withUnsafeBytes { (b: UnsafeRawBufferPointer) in
            var lo = 0, hi = b.count
            while lo < hi {
                let mid = (lo + hi) / 2
                var s = mid, e = mid
                while s > lo, b[s - 1] != 10 { s -= 1 }
                while e < b.count, b[e] != 10 { e += 1 }
                let line = b[s..<e]
                if line.elementsEqual(want) { return true }
                if line.lexicographicallyPrecedes(want) { lo = e + 1 } else { hi = s }
            }
            return false
        }
    }
}
