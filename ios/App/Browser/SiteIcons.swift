import SwiftUI
import WebKit
import ImageIO

/// The icons of your favorites. Each one comes from the site itself, without cookies, and stays on the phone from then on.
@Observable final class SiteIcons {
    static let shared = SiteIcons()
    private(set) var all: [String: UIImage] = [:]
    @ObservationIgnored private let folder: URL
    /// When a site was last asked, so one without an icon isn't asked again and again.
    @ObservationIgnored private var asked: [String: Date] = [:]
    init(folder: URL = Files.home.appending(path: "icons")) { self.folder = folder }

    func of(_ u: URL) -> UIImage? { all[Address.host(u)] }
    /// First those from earlier, then the missing ones, each from its own site.
    func load(_ favorites: [Favorite]) async {
        let want = Dictionary(favorites.map { (Address.host($0.url), $0.url) }) { a, _ in a }.filter { !$0.key.isEmpty }, folder = self.folder
        await Self.tidy(folder, Set(want.keys)); all = all.filter { want[$0.key] != nil }
        let new = want.filter { (asked[$0.key]?.timeIntervalSinceNow ?? -9e9) < -3600 }; guard !new.isEmpty else { return }
        for h in new.keys { asked[h] = .now }
        await withTaskGroup(of: (String, UIImage?).self) { g in
            for (h, u) in new {
                let had = all[h] != nil
                g.addTask {
                    let old = await Self.read(folder, h); if let old, old.fresh || had { return (h, old.image) }
                    if let old { await self.show(h, old.image) }
                    guard let d = await Self.fetch(u) else { return (h, nil) }
                    return (h, await Self.keep(d, folder, h))
                }
            }
            for await (h, i) in g { if let i { show(h, i) } }
        }
    }
    private func show(_ h: String, _ i: UIImage) { withAnimation(Motion.quick) { all[h] = i } }
    /// Some sites only show their icon to a page that is open. So when you visit a favorite without one, the page is asked for it.
    func learn(from w: WKWebView, _ host: String) async {
        guard all[host] == nil, let t = try? await w.callAsyncJavaScript(Self.ask, contentWorld: .defaultClient) as? String, let d = Data(base64Encoded: t), let p = await Self.drawn(d), let i = await Self.keep(p, folder, host) else { return }
        show(host, i)
    }
    private static let ask = """
    const n=e=>parseInt(e.sizes?.value)||(/apple/.test(e.rel)?180:16),l=[...document.querySelectorAll('link[rel~=icon],link[rel^=apple-touch-icon]')].filter(e=>!/svg/.test(e.type+e.href)).sort((a,b)=>Math.abs(n(a)-180)-Math.abs(n(b)-180)).map(e=>e.href);
    for(const u of [...l.slice(0,3),location.origin+'/apple-touch-icon.png']){try{const r=await fetch(u,{credentials:'omit'});if(!r.ok)continue;const b=new Uint8Array(await r.arrayBuffer());if(b.length<100||b.length>2e6)continue;let s='';for(let i=0;i<b.length;i+=8192)s+=String.fromCharCode(...b.subarray(i,i+8192));return btoa(s)}catch{}}return ''
    """

    // MARK: On the phone

    private nonisolated static func file(_ folder: URL, _ h: String) -> URL { folder.appending(path: h.replacing("/", with: "_") + ".png") }
    @concurrent private static func read(_ folder: URL, _ h: String) async -> (image: UIImage, fresh: Bool)? {
        let u = file(folder, h); guard let d = try? Data(contentsOf: u), let i = UIImage(data: d, scale: 3)?.preparingForDisplay() else { return nil }
        let t = (try? u.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast; return (i, t.timeIntervalSinceNow > -30 * 86400)
    }
    @concurrent private static func keep(_ d: Data, _ folder: URL, _ h: String) async -> UIImage? {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true); try? d.write(to: file(folder, h), options: .atomic); return UIImage(data: d, scale: 3)?.preparingForDisplay()
    }
    /// The icon of something that isn't a favorite any more goes too.
    @concurrent private static func tidy(_ folder: URL, _ hosts: Set<String>) async {
        let ok = Set(hosts.map { file(folder, $0).lastPathComponent })
        for f in (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? [] where !ok.contains(f.lastPathComponent) { try? FileManager.default.removeItem(at: f) }
    }

    // MARK: From the site

    private nonisolated static let line: URLSession = {
        let c = URLSessionConfiguration.ephemeral; c.httpCookieStorage = nil; c.httpShouldSetCookies = false; c.urlCache = nil; c.timeoutIntervalForRequest = 12; c.timeoutIntervalForResource = 25
        c.httpAdditionalHeaders = ["User-Agent": "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1"]
        return URLSession(configuration: c)
    }()
    @concurrent private static func fetch(_ site: URL) async -> Data? {
        guard let root = URL(string: "/", relativeTo: site)?.absoluteURL else { return nil }
        var page = "", base = root
        if let (b, r) = try? await line.bytes(from: root), (r as? HTTPURLResponse)?.statusCode == 200 {
            var d = Data(); base = r.url ?? root
            // SiteIcons are named at the top of a page, so the rest of it is left alone.
            do { for try await x in b { d.append(x); if d.count > 500_000 || x == 62 && d.suffix(7) == Data("</head>".utf8) { break } } } catch {}
            b.task.cancel(); page = String(decoding: d, as: UTF8.self)
        }
        var best: (data: Data, side: Int)?
        for u in links(page, base).prefix(6) {
            guard let (d, r) = try? await line.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200, d.count < 3_000_000, let s = side(d), s > best?.side ?? 31 else { continue }
            best = (d, s); if s >= 96 { break }
        }
        guard let best else { return nil }; return await drawn(best.data)
    }
    /// The addresses of the icons that a page names, the best first.
    nonisolated static func links(_ html: String, _ base: URL) -> [URL] {
        var all: [(url: URL, worth: Int)] = []
        for m in html.matches(of: #/(?i)<link\b[^>]*>/#) {
            func say(_ name: String) -> String? { (try? Regex(#"(?i)\s\#(name)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#)).flatMap { String(m.output).firstMatch(of: $0) }.flatMap { r in (1...3).lazy.compactMap { r.output[$0].substring }.first }.map(String.init) }
            guard let rel = say("rel")?.lowercased(), let href = say("href")?.replacing("&amp;", with: "&"), let u = URL(string: href, relativeTo: base)?.absoluteURL, ["http", "https"].contains(u.scheme ?? "") else { continue }
            let words = rel.split(separator: " "), touch = words.contains { $0.hasPrefix("apple-touch-icon") }
            guard touch || words.contains("icon"), u.pathExtension.lowercased() != "svg", say("type")?.contains("svg") != true else { continue }
            let n = say("sizes").flatMap { Int($0.prefix { $0.isNumber }) } ?? (touch ? 180 : 16)
            all.append((u, touch ? 2000 - abs(n - 180) : n >= 96 ? 1000 - abs(n - 180) : n))
        }
        if !all.contains(where: { $0.worth > 1000 }), let u = URL(string: "/apple-touch-icon.png", relativeTo: base)?.absoluteURL { all.append((u, 500)) }
        if let u = URL(string: "/favicon.ico", relativeTo: base)?.absoluteURL { all.append((u, 1)) }
        var seen: Set<URL> = []; return all.sorted { $0.worth > $1.worth }.map(\.url).filter { seen.insert($0).inserted }
    }

    // MARK: The same shape for all

    private nonisolated static func largest(_ d: Data) -> CGImage? {
        guard let s = CGImageSourceCreateWithData(d as CFData, nil) else { return nil }
        return (0..<CGImageSourceGetCount(s)).compactMap { i in CGImageSourceCreateThumbnailAtIndex(s, i, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: 180, kCGImageSourceCreateThumbnailWithTransform: true] as CFDictionary) }.max { $0.width < $1.width }
    }
    private nonisolated static func side(_ d: Data) -> Int? { largest(d).map { min($0.width, $0.height) } }
    /// Fills the whole square. An icon that is only a shape gets a plate that it can be seen on.
    @concurrent static func drawn(_ d: Data) async -> Data? {
        guard let i = largest(d), i.width >= 16, i.height >= 16 else { return nil }
        let n = 180, full = CGRect(x: 0, y: 0, width: n, height: n)
        func sheet() -> CGContext? { let c = CGContext(data: nil, width: n, height: n, bitsPerComponent: 8, bytesPerRow: n * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue); c?.interpolationQuality = .high; return c }
        guard let a = sheet(), let b = sheet() else { return nil }
        a.draw(i, in: full); guard let p = a.data?.assumingMemoryBound(to: UInt8.self) else { return nil }
        func at(_ x: Int, _ y: Int) -> SIMD4<Double> { let o = (y * n + x) * 4; return SIMD4(Double(p[o]), Double(p[o + 1]), Double(p[o + 2]), Double(p[o + 3])) / 255 }
        var solid = 0.0, bright = 0.0
        for y in stride(from: 0, to: n, by: 3) { for x in stride(from: 0, to: n, by: 3) { let c = at(x, y); solid += c.w; bright += 0.3 * c.x + 0.59 * c.y + 0.11 * c.z } }
        bright /= max(solid, 1); solid /= 3600
        let edges = [at(n / 2, 3), at(n / 2, n - 4), at(3, n / 2), at(n - 4, n / 2)]
        func fill(_ c: SIMD4<Double>) { b.setFillColor(CGColor(srgbRed: c.x, green: c.y, blue: c.z, alpha: 1)); b.fill(full) }
        if edges.allSatisfy({ $0.w > 0.97 }), solid > 0.70, i.width >= 60 { fill(edges.reduce(.zero, +) / 4); b.draw(i, in: full) } else {
            fill(bright < 0.24 ? SIMD4(0.95, 0.95, 0.96, 1) : SIMD4(0.118, 0.122, 0.133, 1)); let s = i.width < 60 ? 84.0 : 116.0; b.draw(i, in: CGRect(x: (Double(n) - s) / 2, y: (Double(n) - s) / 2, width: s, height: s))
        }
        guard let o = b.makeImage() else { return nil }; return UIImage(cgImage: o).pngData()
    }
}

/// A site's icon, or its first letter until there is one.
struct SiteIcon: View {
    let favorite: Favorite
    var side: CGFloat = 58
    var body: some View {
        ZStack {
            if let i = SiteIcons.shared.of(favorite.url) { Image(uiImage: i).resizable().transition(.opacity) } else { ZStack { Look.card2; Text(favorite.title.prefix(1).uppercased()).inter(side * 0.42, 590, Look.mid).dynamicTypeSize(.large) }.transition(.opacity) }
        }.frame(width: side, height: side).clipShape(.rect(cornerRadius: side * 0.235, style: .continuous)).accessibilityHidden(true)
    }
}

/// An icon with its name under it. Four of them fill a row.
struct SiteCell: View {
    let favorite: Favorite, width: CGFloat
    var spot: ((CGRect) -> Void)?
    var body: some View {
        VStack(spacing: 8) {
            SiteIcon(favorite: favorite).onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { spot?($0) }
            Text(favorite.title).inter(13, 400, Look.mid).lineLimit(1).dynamicTypeSize(...DynamicTypeSize.accessibility1).padding(.horizontal, 3)
        }.frame(width: width).contentShape(.rect)
    }
}
