import Foundation
import Network
import Synchronization

/// One finished speed test.
nonisolated struct Speed: Codable, Sendable, Identifiable, Equatable {
    var id = UUID(), date = Date.now
    /// Megabits per second, and milliseconds.
    let down: Double, up: Double, delay: Double
    let mobile: Bool

    /// What the connection is good enough for.
    var words: String {
        if down >= 5, delay > 150 { return "Fast, but slow to answer.\nCalls and games may lag." }
        if down >= 100, up >= 20 { return "Good for everything,\nalso with many people at once." }
        if down >= 25, up >= 3 { return "Good for 4K video and calls." }
        if down >= 5, up >= 1.5 { return "Good for HD video and calls." }
        if down >= 1.5 { return "Good for reading and music.\nVideo may stop now and then." }
        return "Slow. Pages take a while."
    }
    /// Three digits at most: 0.42, 9.4, 94, 348.
    static func number(_ v: Double) -> String { v < 0.995 ? String(format: "%.2f", v) : v < 9.95 ? String(format: "%.1f", v) : String(Int(v.rounded())) }
}

/// The speed test. It gets and sends test files at Cloudflare for a few seconds, and only when you ask for it.
@Observable final class Meter {
    enum Phase: Equatable { case ready, delay, down, up, done, failed(String) }
    private(set) var phase = Phase.ready
    /// The speed right now, in megabits per second.
    private(set) var now = 0.0
    private(set) var last: Speed?
    private(set) var delay: Double?
    private(set) var down: Double?
    private(set) var past: [Speed]
    @ObservationIgnored private let file: URL?
    @ObservationIgnored private var work: Task<Void, Never>?
    init(file: URL? = Files.home.appending(path: "speed.json")) { self.file = file; past = file.flatMap(Files.read) ?? [] }

    var running: Bool { [.delay, .down, .up].contains(phase) }
    /// What the light around the island makes of it.
    var rush: Ring.Rush { Ring.Rush(hurry: phase == .down || phase == .up ? Galaxy.hurry(now) : 0, way: phase == .up ? -1 : phase == .delay || phase == .down ? 1 : 0, down: down ?? (phase == .down ? now : 0), up: last?.up ?? (phase == .up ? now : 0)) }

    #if DEBUG
    /// The same every time and without a network, to look at it.
    func pretend(_ d: Double, _ u: Double) {
        work?.cancel(); now = 0; delay = nil; down = nil; last = nil; phase = .delay
        work = Task {
            func wait(_ s: Double) async { try? await Task.sleep(for: .seconds(s)) }
            await wait(0.9); if d <= 0 { phase = .failed(Trouble.silent.words); return }; delay = 12; phase = .down
            for i in 1...38 { await wait(0.1); let t = Double(i) / 10; now = d * (1 - exp(-t * 1.5)) * (1 + 0.05 * sin(t * 3.1)); if Task.isCancelled { return } }
            down = d; now = 0; phase = .up
            for i in 1...34 { await wait(0.1); let t = Double(i) / 10; now = u * (1 - exp(-t * 1.7)) * (1 + 0.05 * sin(t * 3.7)); if Task.isCancelled { return } }
            let s = Speed(down: d, up: u, delay: 12, mobile: false); now = d; last = s; phase = .done
        }
    }
    #endif

    func start() {
        work?.cancel(); now = 0; delay = nil; down = nil; last = nil; phase = .delay
        work = Task {
            do {
                let mobile = await Self.path()?.usesInterfaceType(.cellular) == true, wait = await Self.delays()
                try Task.checkCancellation()
                guard let wait = Self.middle(wait) else { throw Trouble.silent }
                delay = wait; phase = .down
                let d = try await run(up: false, most: mobile ? 60_000_000 : 250_000_000); down = d; now = 0; phase = .up
                let u = try await run(up: true, most: mobile ? 25_000_000 : 120_000_000)
                let s = Speed(down: d, up: u, delay: wait, mobile: mobile)
                now = d; last = s; past.insert(s, at: 0); if past.count > 60 { past.removeLast(past.count - 60) }; save(); phase = .done
            } catch let e as Trouble { now = 0; phase = .failed(e.words) } catch {}
        }
    }
    func stop() { work?.cancel(); work = nil; now = 0; phase = .ready }
    func remove(_ s: Speed) { past.removeAll { $0.id == s.id }; save() }
    func removeAll() { past = []; save() }
    private func save() { if let file { Files.write(past, file) } }

    private enum Trouble: Error { case silent, refused
        var words: String { switch self { case .silent: "The test server is not answering.\nCheck that you are connected."; case .refused: "The test server needs a short break.\nTry again in a few minutes." } }
    }

    // MARK: Measuring

    nonisolated static let server = "speed.cloudflare.com"

    private func run(up: Bool, most: Int) async throws -> Double {
        let tally = Tally(), lanes = (0..<5).map { _ in Lane(tally, up: up) }, began = ContinuousClock.now
        defer { tally.open.store(false, ordering: .relaxed); lanes.forEach { $0.end() } }
        lanes.forEach { $0.next() }
        var marks: [Mark] = [Mark(t: 0, n: 0)]
        while true {
            try await Task.sleep(for: .milliseconds(100))
            let t = Double((ContinuousClock.now - began) / .milliseconds(1)) / 1000, n = tally.bytes.load(ordering: .relaxed)
            marks.append(Mark(t: t, n: n)); now = Self.rate(marks, since: max(0, t - 1))
            if tally.refused.load(ordering: .relaxed) >= Lane.patience { if n > 2_000_000, t > 1 { break }; throw Trouble.refused }
            if n == 0, t > 8 || tally.broken.load(ordering: .relaxed) >= Lane.patience { throw Trouble.silent }
            if t >= 8 || n >= most && t >= 1 || Self.steady(marks) { break }
        }
        return Self.rate(marks)
    }

    nonisolated struct Mark { let t: Double, n: Int }
    /// Megabits per second. Every connection starts slowly, so the start doesn't count.
    nonisolated static func rate(_ m: [Mark], since: Double? = nil) -> Double {
        guard let end = m.last, end.n > 0 else { return 0 }
        let from = m.last { $0.t <= since ?? min(1.5, end.t * 0.3) } ?? m[0]
        return end.t > from.t ? Double(end.n - from.n) * 8 / 1e6 / (end.t - from.t) : 0
    }
    /// The speed has stopped changing, so more of the same would only use your data.
    nonisolated static func steady(_ m: [Mark]) -> Bool {
        guard let end = m.last, end.t >= 4 else { return false }
        let parts = (0..<4).map { i in let a = end.t - Double(4 - i) * 0.6, b = a + 0.6; return rate(m.filter { $0.t <= b + 0.01 }, since: a) }
        guard let low = parts.min(), let high = parts.max(), high > 0 else { return false }
        return (high - low) / high < 0.05
    }
    nonisolated static func middle(_ v: [Double]) -> Double? { v.isEmpty ? nil : v.sorted()[v.count / 2] }

    /// How long the first hello to the server takes to come back. One after another, so they don't slow each other down.
    @concurrent private static func delays() async -> [Double] {
        var out: [Double] = []
        for _ in 0..<7 { guard !Task.isCancelled else { break }; if let d = await Reach.hello(server, 443, within: 2) { out.append(d) } else if out.isEmpty { break } }
        return out
    }
    /// How the iPhone is connected right now.
    @concurrent static func path() async -> NWPath? { for await p in NWPathMonitor() { return p }; return nil }
}

/// What has come through on all lanes together.
private nonisolated final class Tally: Sendable { let bytes = Atomic<Int>(0), refused = Atomic<Int>(0), broken = Atomic<Int>(0), open = Atomic<Bool>(true) }

/// One of several connections at the same time. When a file is through, it takes the next one.
private nonisolated final class Lane: NSObject, URLSessionDataDelegate, Sendable {
    static let patience = 8
    private static let load = Data(count: 10_000_000)
    private let tally: Tally, up: Bool, first = Atomic<Bool>(true), session = Mutex<URLSession?>(nil)
    init(_ t: Tally, up: Bool) {
        tally = t; self.up = up; super.init()
        let c = URLSessionConfiguration.ephemeral; c.requestCachePolicy = .reloadIgnoringLocalCacheData; c.timeoutIntervalForRequest = 8; c.httpCookieStorage = nil; c.urlCache = nil
        // Otherwise your language, app and system version would go along.
        c.httpAdditionalHeaders = ["User-Agent": "Mozilla/5.0", "Accept-Language": "en"]
        let s = URLSession(configuration: c, delegate: self, delegateQueue: nil); session.withLock { $0 = s }
    }
    func next() {
        guard tally.open.load(ordering: .relaxed) else { return }
        // The server says no to very large files.
        let size = first.exchange(false, ordering: .relaxed) ? 10_000_000 : 25_000_000
        session.withLock { s in
            guard let s else { return }
            if up {
                var r = URLRequest(url: URL(string: "https://\(Meter.server)/__up")!); r.httpMethod = "POST"; r.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
                s.uploadTask(with: r, from: Self.load).resume()
            } else { s.dataTask(with: URL(string: "https://\(Meter.server)/__down?bytes=\(size)")!).resume() }
        }
    }
    func end() { session.withLock { $0?.invalidateAndCancel(); $0 = nil } }
    private func later() { DispatchQueue.global().asyncAfter(deadline: .now() + 0.4) { self.next() } }

    func urlSession(_ s: URLSession, dataTask t: URLSessionDataTask, didReceive r: URLResponse) async -> URLSession.ResponseDisposition {
        if (r as? HTTPURLResponse)?.statusCode == 200 { return .allow }
        if tally.refused.add(1, ordering: .relaxed).newValue < Self.patience { later() }
        return .cancel
    }
    func urlSession(_ s: URLSession, dataTask t: URLSessionDataTask, didReceive d: Data) { if !up { tally.bytes.add(d.count, ordering: .relaxed) } }
    func urlSession(_ s: URLSession, task t: URLSessionTask, didSendBodyData n: Int64, totalBytesSent: Int64, totalBytesExpectedToSend: Int64) { if up { tally.bytes.add(Int(n), ordering: .relaxed) } }
    func urlSession(_ s: URLSession, task t: URLSessionTask, didCompleteWithError e: (any Error)?) {
        guard let e else { return next() }
        if (e as NSError).code != NSURLErrorCancelled, tally.broken.add(1, ordering: .relaxed).newValue < Self.patience { later() }
    }
}
