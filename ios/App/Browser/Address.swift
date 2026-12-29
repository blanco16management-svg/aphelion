import Foundation

nonisolated struct Engine: Identifiable, Hashable {
    let name: String, start: String
    var id: String { name }
    static let all = [
        Engine(name: "Google", start: "https://www.google.com/search?q="), Engine(name: "DuckDuckGo", start: "https://duckduckgo.com/?q="),
        Engine(name: "Brave Search", start: "https://search.brave.com/search?q="), Engine(name: "Startpage", start: "https://www.startpage.com/sp/search?query="),
        Engine(name: "Ecosia", start: "https://www.ecosia.org/search?q="), Engine(name: "Bing", start: "https://www.bing.com/search?q="),
    ]
    static func named(_ n: String) -> Engine { all.first { $0.name == n } ?? all[0] }
}

/// What typed text means, and how an address is shown. The same rules as on the desktop.
nonisolated enum Address {
    static func resolve(_ typed: String, engine: Engine) -> URL? {
        site(typed) ?? search(typed, engine: engine)
    }

    /// A site, if the text looks like one.
    static func site(_ typed: String) -> URL? {
        let t = typed.trimmingCharacters(in: .whitespacesAndNewlines), low = t.lowercased()
        if low.hasPrefix("http://") || low.hasPrefix("https://") { return URL(string: t).flatMap { $0.host()?.isEmpty == false ? $0 : nil } }
        guard !t.isEmpty, !t.contains(where: \.isWhitespace) else { return nil }
        var host = String(t.prefix { !"/?#".contains($0) })
        // An @ after the address belongs to the page, like youtube.com/@name. Before it, this is a mail address.
        guard !host.contains("@") else { return nil }
        if let i = host.lastIndex(of: ":") {
            let port = host[host.index(after: i)...]
            guard !port.isEmpty, port.allSatisfy(\.isASCII), port.allSatisfy(\.isNumber) else { return nil }
            host = String(host[..<i])
        }
        let parts = host.split(separator: ".", omittingEmptySubsequences: false)
        let ip = parts.count == 4 && parts.allSatisfy { UInt8($0) != nil }, local = host.lowercased() == "localhost" || ip
        let named = parts.count > 1 && !parts.contains("") && parts.last!.count >= 2 && parts.last!.allSatisfy(\.isLetter)
        return local || named ? URL(string: "\(local ? "http" : "https")://\(t)") : nil
    }

    static func search(_ typed: String, engine: Engine) -> URL? {
        let t = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return nil }
        var ok = CharacterSet(charactersIn: "*-._"); ok.formUnion(.init(charactersIn: "a"..."z")); ok.formUnion(.init(charactersIn: "A"..."Z")); ok.formUnion(.init(charactersIn: "0"..."9")); ok.insert(" ")
        return URL(string: engine.start + (t.addingPercentEncoding(withAllowedCharacters: ok) ?? "").replacingOccurrences(of: " ", with: "+"))
    }

    /// The words that were searched for, when the address is a search.
    static func words(_ url: URL) -> String? {
        // Almost no page is a search, so its host is looked at before anything else.
        guard let h = url.host(), let e = engines.first(where: { $0.host == h }), let u = URLComponents(url: url, resolvingAgainstBaseURL: false), u.scheme == "https", e.path == u.path || e.path.isEmpty else { return nil }
        let raw = u.percentEncodedQueryItems?.first { $0.name == e.key }?.value
        return raw?.replacingOccurrences(of: "+", with: " ").removingPercentEncoding.flatMap { $0.isEmpty ? nil : $0 }
    }
    private static let engines: [(host: String, path: String, key: String)] = Engine.all.compactMap { URLComponents(string: $0.start) }.map { ($0.host ?? "", $0.path, $0.queryItems?.first?.name ?? "") }

    /// The address as you would type it: the words of a search, or a site without "https://".
    static func plain(_ url: URL) -> String {
        if let w = words(url) { return w }
        var s = url.absoluteString
        if s.hasPrefix("https://") { s.removeFirst(8) }
        if s.hasSuffix("/"), s.count(where: { $0 == "/" }) == 1 { s.removeLast() }
        return s
    }

    static func host(_ url: URL?) -> String {
        guard let h = url?.host() else { return "" }
        return h.hasPrefix("www.") ? String(h.dropFirst(4)) : h
    }

    /// The site, whether you see its page for phones or not: "en.m.wikipedia.org" is "en.wikipedia.org".
    static func site(of url: URL?) -> String { let h = host(url), p = h.split(separator: "."), q = p.filter { $0 != "m" && $0 != "mobile" }; return q.count > 1 && q.count == p.count - 1 ? q.joined(separator: ".") : h }
    /// The address of the page for computers, where a site keeps another one for phones.
    static func wide(_ url: URL) -> URL { let h = site(of: url); guard h != host(url), var c = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return url }; c.host = h; return c.url ?? url }

    /// "open.spotify.com" is "Spotify".
    /// "Comet - Wikipedia" is just "Comet" where there is little room and the site can be seen anyway.
    static func short(_ title: String, _ host: String) -> String {
        for s in [" - ", " | ", " – ", " — ", " · "] {
            guard let r = title.range(of: s, options: .backwards), r.lowerBound > title.startIndex, title[r.upperBound...].lowercased() == name(host).lowercased() else { continue }
            return String(title[..<r.lowerBound])
        }
        return title
    }
    static func name(_ host: String) -> String {
        let p = host.split(separator: ".").map(String.init)
        guard !p.isEmpty else { return host }
        let two = p.count > 2 && ["co", "com", "org", "net", "ac", "gov"].contains(p[p.count - 2])
        let n = p[max(0, p.count - (two ? 3 : 2))]
        let known = ["youtube": "YouTube", "github": "GitHub", "duckduckgo": "DuckDuckGo", "soundcloud": "SoundCloud"]
        return known[n] ?? (n.count <= 3 ? n.uppercased() : n.prefix(1).uppercased() + n.dropFirst())
    }
}

/// A page you visited, ready to be compared with what you type. Working this out takes longer than comparing, so it is kept.
nonisolated struct Key: Sendable {
    let host: String, words: String?, title: String
    /// The front page of its site.
    let front: Bool
    private let text: [UInt8], address: [UInt8]
    init(_ url: URL, _ t: String) {
        host = Address.host(url); words = Address.words(url); title = t; front = url.path().count < 2 && url.query() == nil
        text = Array((" " + (words ?? t).lowercased()).utf8); address = Array(url.absoluteString.lowercased().utf8)
    }
    struct Word { let text: String, start: [UInt8], inside: [UInt8]; init(_ s: String) { text = s; start = Array((" " + s).utf8); inside = Array(s.utf8) } }
    /// Every word starts the site or a word of the title. A longer one may also be anywhere in the address.
    func fits(_ all: [Word]) -> Bool { all.allSatisfy { w in host.hasPrefix(w.text) || Self.has(text, w.start) || w.inside.count > 3 && Self.has(address, w.inside) } }
    /// All of it, anywhere.
    func holds(_ w: Word) -> Bool { Self.has(text, w.inside) || Self.has(address, w.inside) }
    private static func has(_ a: [UInt8], _ b: [UInt8]) -> Bool { a.withUnsafeBytes { p in b.withUnsafeBytes { q in memmem(p.baseAddress!, p.count, q.baseAddress!, q.count) != nil } } }
}

struct Suggestion: Identifiable, Equatable {
    enum Kind: Equatable { case site, search, history, tab(UUID), speed }
    let kind: Kind, title: String, url: URL
    var id: String { "\(kind)\(url.absoluteString)" }
    var icon: String { switch kind { case .site: "globe"; case .search: "search"; case .history: "clock"; case .tab: "tabs"; case .speed: "speed" } }

    /// The best answers first, and the rest of the address when the text is the start of a site you know.
    static func find(_ typed: String, visits: [Visit], keys: [Key]? = nil, favorites: [Favorite], tabs: [(id: UUID, title: String, url: URL)], engine: Engine, limit: Int = 5) -> (list: [Suggestion], rest: String?) {
        let t = typed.trimmingCharacters(in: .whitespaces), low = t.lowercased()
        guard !low.isEmpty else { return ([], nil) }
        var out: [Suggestion] = [], rest: String?
        func add(_ s: Suggestion) { if out.count < limit, !out.contains(where: { $0.url == s.url || $0.title == s.title && $0.kind == s.kind }) { out.append(s) } }

        // A site you know that starts with this.
        let keys = keys ?? visits.map { Key($0.url, $0.title) }; var hosts: [String: Double] = [:]
        if !low.contains(where: { "/ ".contains($0) }) {
            for f in favorites { let h = Address.host(f.url); if h.hasPrefix(low) { hosts[h, default: 0] += 40 } }
            for (i, k) in keys.enumerated() where k.words == nil && k.host.hasPrefix(low) { hosts[k.host, default: 0] += Double(visits[i].count) }
        }
        if let best = hosts.max(by: { ($0.value, $1.key) < ($1.value, $0.key) }), let u = URL(string: "https://\(best.key)") {
            let real = keys.firstIndex { $0.front && $0.host == best.key }.map { visits[$0].url } ?? favorites.first { Address.host($0.url) == best.key }?.url ?? u
            rest = String(best.key.dropFirst(low.count))
            add(Suggestion(kind: .site, title: best.key, url: real))
        }
        // A favorite by its name, like "spo" for Spotify.
        for f in favorites where f.title.lowercased().hasPrefix(low) { add(Suggestion(kind: .site, title: f.title, url: f.url)) }
        if let u = Address.site(t) { add(Suggestion(kind: .site, title: Address.host(u), url: u)) }
        if let u = Address.search(t, engine: engine) { add(Suggestion(kind: .search, title: t, url: u)) }
        if low.count > 2, "speed test".hasPrefix(low) || "speedtest".hasPrefix(low) { add(Suggestion(kind: .speed, title: "Speed test", url: Door.speed.url)) }

        let words = low.split(separator: " ").map { Key.Word(String($0)) }
        for x in tabs where Key(x.url, x.title).fits(words) { add(Suggestion(kind: .tab(x.id), title: x.title, url: x.url)) }
        // Only the best few, without putting thousands of others in order first.
        var top: [Int] = []; let better = { (a: Int, b: Int) in (visits[a].count, visits[a].last) > (visits[b].count, visits[b].last) }
        for i in keys.indices where (top.count < limit || better(i, top[limit - 1])) && keys[i].fits(words) { top.insert(i, at: top.firstIndex { better(i, $0) } ?? top.count); if top.count > limit { top.removeLast() } }
        for i in top {
            let v = visits[i]
            if let w = keys[i].words { add(Suggestion(kind: .search, title: w, url: v.url)) } else { add(Suggestion(kind: .history, title: v.title.isEmpty ? Address.host(v.url) : v.title, url: v.url)) }
        }
        return (out, rest?.isEmpty == true ? nil : rest)
    }
}
