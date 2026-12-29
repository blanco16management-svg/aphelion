import WebKit

/// Blocks ads and trackers with Apple's content rules. WebKit does the matching, so it costs Aphelion nothing while you browse.
@Observable final class Blocker {
    static let shared = Blocker()
    private(set) var rules: [WKContentRuleList] = [] { didSet { made += 1 } }
    /// Goes up with every change, so pages know when to take the new ones.
    private(set) var made = 0
    /// What keeps private tabs from going around Tor.
    private(set) var guardian: WKContentRuleList? { didSet { made += 1 } }
    @ObservationIgnored private var work: Task<Void, Never>?

    /// Pages wait for this, so nothing ever loads before blocking works.
    func ready() async {
        if work == nil { work = Task { await self.load() } }
        await work?.value
    }
    /// Standard leaves what a site loads from itself alone, so it keeps working. Strict stops that too.
    var strict = false { didSet { if strict != oldValue, let before = work { work = Task { await before.value; await self.load() } } } }

    private func load() async {
        guard let store = WKContentRuleListStore.default() else { return }
        if guardian == nil { guardian = try? await store.compileContentRuleList(forIdentifier: "tor", encodedContentRuleList: Onion.rules) }
        let v = Lists.shared.version; guard !v.isEmpty else { return }
        let old = await store.availableIdentifiers() ?? [], want = Self.names(strict, v)
        // Right after an update the new rules take a few seconds. Until then the ones from before go on blocking, so no page waits.
        if !want.allSatisfy(old.contains) {
            var before: [WKContentRuleList] = []
            if rules.isEmpty { for n in ["ads-", "trackers-", "hide-"] { if let o = old.last(where: { $0.hasPrefix(n) }), let r = try? await store.contentRuleList(forIdentifier: o) { before.append(r) } } } else { before = rules }
            if before.count > 1 { rules = before; Task { await self.renew(old, v, store) }; return }
        }
        await renew(old, v, store)
    }
    private static func names(_ strict: Bool, _ v: String) -> [String] { let l = strict ? "strict" : "standard"; return ["ads-\(l)-\(v)", "trackers-\(l)-\(v)", "hide-\(v)"] }
    private func renew(_ old: [String], _ v: String, _ store: WKContentRuleListStore) async {
        let level = strict, n = Self.names(level, v)
        async let a = Self.list("ads", v, n[0], own: level, store), b = Self.list("trackers", v, n[1], own: level, store), c = Self.list("hide", v, n[2], own: true, store)
        let new = await [a, b, c].compactMap { $0 }; guard level == strict else { return }
        // WebKit didn't want newer ones from the website: back to those that work.
        if new.count < 3, v != Lists.built { Lists.shared.refuse(v); return await load() }
        if new.count == 3 || rules.isEmpty { rules = new; version = v; hosts = Self.known(v) }
        #if DEBUG
        NSLog("HB rules ready, %d lists", rules.count)
        #endif
        if new.count == 3 { Lists.shared.tidy(); for o in old where !o.hasSuffix(v) && o != "tor" { try? await store.removeContentRuleList(forIdentifier: o) } }
    }
    /// `own`: also stop what a site loads from itself.
    private static func list(_ name: String, _ v: String, _ id: String, own: Bool, _ store: WKContentRuleListStore) async -> WKContentRuleList? {
        if let r = try? await store.contentRuleList(forIdentifier: id) { return r }
        guard let u = Lists.shared.file(name + ".json", v), var text = await read(u) else { return nil }
        if !own, text.last == "]" { text.removeLast(); text += #",{"action":{"type":"ignore-previous-rules"},"trigger":{"url-filter":".*","load-type":["first-party"]}}]"# }
        return try? await store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: text)
    }
    @concurrent private static func read(_ u: URL) async -> String? { try? String(contentsOf: u, encoding: .utf8) }

    func apply(_ on: Bool, tor: Bool = false, to c: WKUserContentController) { c.removeAllContentRuleLists(); if tor, let guardian { c.add(guardian) }; if on { rules.forEach(c.add) } }

    // WebKit doesn't say what it blocked, so Aphelion counts failed loads from blocked domains: a real number, but on the low side.
    @ObservationIgnored private lazy var hosts = Self.known(Lists.built)
    private static func known(_ v: String) -> Hosts { Hosts(Lists.shared.file("hosts.txt", v).flatMap { try? Data(contentsOf: $0, options: .mappedIfSafe) } ?? Data()) }

    /// Which day the lists in use are from.
    private(set) var version = Lists.built
    /// Once a day at most: are there newer lists? They are made ready while the old ones go on working.
    func refresh(_ d: UserDefaults = .standard) async {
        guard (d.object(forKey: "lists.looked") as? Date ?? .distantPast).timeIntervalSinceNow < -86400 else { return }
        await ready(); d.set(Date.now, forKey: "lists.looked")
        #if DEBUG
        defer { NSLog("HB lists from %@", version) }
        #endif
        if await Lists.shared.look() { let before = self.work; self.work = Task { await before?.value; await self.load() }; await self.work?.value }
    }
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
