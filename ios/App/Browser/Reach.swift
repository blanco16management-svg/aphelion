import Foundation
import Network
import Synchronization

/// Finds out where it stops when a page doesn't come: at your iPhone, on the way out, or at the site.
nonisolated enum Reach {
    enum Verdict: Equatable, Sendable {
        case offline, signIn, silent(mobile: Bool), names, site
        /// What it says under the problem.
        var words: String {
            switch self {
            case .offline: "Your iPhone has no Wi-Fi and no mobile data right now."
            case .signIn: "This Wi-Fi wants you to sign in first."
            case .silent(let mobile): mobile ? "Your mobile data is on, but nothing comes through.\nThe problem is the coverage or your operator." : "Your Wi-Fi is on, but nothing comes through.\nThe problem is the router or your internet provider."
            case .names: "Your internet works, but it can’t find sites by name.\nThe problem is the router or your internet provider."
            case .site: "Your internet works.\nThe problem is the site."
            }
        }
    }

    /// Asks the same page at Apple that every iPhone uses to see if a Wi-Fi works.
    @concurrent static func check() async -> Verdict {
        guard let p = await Meter.path(), p.status == .satisfied else { return .offline }
        async let page = ask(apple, 80, "GET /hotspot-detect.html HTTP/1.0\r\nHost: \(apple)\r\nConnection: close\r\n\r\n"), plain = hello("1.1.1.1", 443, within: 4)
        return judge(page: await page, plain: await plain != nil, mobile: p.usesInterfaceType(.cellular))
    }
    static let apple = "captive.apple.com"
    static func judge(page: String?, plain: Bool, mobile: Bool) -> Verdict {
        if let page { return page.contains("Success") ? .site : .signIn }
        return plain ? .names : .silent(mobile: mobile)
    }

    /// Your phone, or something on your own network.
    static func own(_ host: String) -> Bool {
        let h = host.lowercased().trimmingCharacters(in: ["[", "]"]), n = h.split(separator: ".").compactMap { UInt8($0) }
        if h.contains(":") { return h.hasPrefix("::") || ["fc", "fd", "fe"].contains(h.prefix(2)) }
        if n.count == 4, h.split(separator: ".").count == 4 { return [0, 10, 127].contains(n[0]) || n[0] == 192 && n[1] == 168 || n[0] == 169 && n[1] == 254 || n[0] == 172 && 16...31 ~= n[1] }
        return h.isEmpty || h == "localhost" || h.hasSuffix(".localhost") || h.hasSuffix(".local")
    }
    /// Only for sites out on the internet, and only when the problem can be the connection.
    static func helps(_ code: Int, _ host: String) -> Bool {
        let h = host.lowercased()
        if own(h) || !h.contains(".") || h.split(separator: ".").allSatisfy({ UInt8($0) != nil }) { return false }
        return [NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed, NSURLErrorTimedOut, NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost, NSURLErrorSecureConnectionFailed].contains(code)
    }

    // MARK: Knocking

    /// Milliseconds until the other side has said hello back, or nil when nobody answers.
    @concurrent static func hello(_ host: String, _ port: UInt16, within: Double) async -> Double? {
        await knock(host, port, within) { c, done in
            c.requestEstablishmentReport(queue: .global()) { r in done(r?.handshakes.first.map { $0.handshakeRTT * 1000 } ?? r.map { $0.duration * 1000 }) }
        }
    }
    /// Sends a few words and gives back what comes.
    @concurrent private static func ask(_ host: String, _ port: UInt16, _ words: String) async -> String? {
        await knock(host, port, 5) { c, done in
            c.send(content: Data(words.utf8), completion: .contentProcessed { _ in })
            @Sendable func more(_ sofar: Data) {
                c.receive(minimumIncompleteLength: 1, maximumLength: 16384) { d, _, end, e in
                    let all = sofar + (d ?? Data())
                    if end || e != nil || all.count > 32768 { done(all.isEmpty ? nil : String(decoding: all, as: UTF8.self)) } else { more(all) }
                }
            }
            more(Data())
        }
    }
    private static func knock<T: Sendable>(_ host: String, _ port: UInt16, _ within: Double, _ open: @escaping @Sendable (NWConnection, @escaping @Sendable (T?) -> Void) -> Void) async -> T? {
        let c = NWConnection(host: NWEndpoint.Host(host), port: NWEndpoint.Port(rawValue: port)!, using: .tcp), answer = Once<T>()
        return await withTaskCancellationHandler {
            await withCheckedContinuation { k in
                answer.wait(k)
                let done: @Sendable (T?) -> Void = { v in if answer.give(v) { c.cancel() } }
                c.stateUpdateHandler = { s in switch s { case .ready: open(c, done); case .failed, .cancelled, .waiting: done(nil); default: break } }
                c.start(queue: .global())
                DispatchQueue.global().asyncAfter(deadline: .now() + within) { done(nil) }
            }
        } onCancel: { if answer.give(nil) { c.cancel() } }
    }
    /// Gives one answer, whoever comes first.
    private final class Once<T: Sendable>: Sendable {
        private let k = Mutex<(CheckedContinuation<T?, Never>?, Bool)>((nil, false))
        func wait(_ c: CheckedContinuation<T?, Never>) { let late = k.withLock { s in if s.1 { return true }; s.0 = c; return false }; if late { c.resume(returning: nil) } }
        func give(_ v: T?) -> Bool {
            let c = k.withLock { s -> CheckedContinuation<T?, Never>?? in if s.1 { return .none }; s.1 = true; let c = s.0; s.0 = nil; return .some(c) }
            guard let c else { return false }; c?.resume(returning: v); return true
        }
    }
}
