import AphelionTor
import Network
import SwiftUI
import WebKit

/// "Use Tor" for private tabs: Tor runs inside Aphelion, and WebKit sends everything through it.
/// If Tor isn't connected the page waits or fails. It never falls back to the normal connection.
@Observable final class Onion {
    static let shared = Onion()
    enum Phase { case off, connecting, on, failed }
    private(set) var phase = Phase.off
    /// It just connected.
    @ObservationIgnored var joined: (() -> Void)?
    @ObservationIgnored private var door: TorDoor?
    @ObservationIgnored private var watch: Task<Void, Never>?

    /// From here on everything in these tabs goes through Tor. If that can't be set up, nothing gets out at all.
    func lead(_ s: WKWebsiteDataStore) {
        close()
        var d = TorDoor(), way = ProxyConfiguration(socksv5Proxy: .hostPort(host: "127.0.0.1", port: 9))
        if tor_open(Files.home.appending(path: "tor").path(percentEncoded: false), URL.cachesDirectory.appending(path: "tor").path(percentEncoded: false), &d), let port = NWEndpoint.Port(rawValue: d.port) {
            door = d
            way = ProxyConfiguration(socksv5Proxy: .hostPort(host: "127.0.0.1", port: port))
            way.applyCredential(username: Self.text(d.name), password: Self.text(d.secret))
        }
        way.allowFailover = false
        s.proxyConfigurations = [way]
        follow()
    }
    /// Cuts everything that goes through Tor for these tabs. The next ones get new routes.
    func close() { if let h = door?.handle { tor_close(h) }; door = nil; watch?.cancel(); watch = nil; phase = .off }
    func again() { tor_again() }
    func rest() { if door != nil { tor_rest(true) } }
    /// iOS may close the way in while you are away. Then the tabs get a new one.
    func back(_ s: WKWebsiteDataStore?) {
        guard let d = door, let s else { return }
        tor_rest(false)
        Task { if await Reach.hello("127.0.0.1", d.port, within: 1) == nil, door?.port == d.port { lead(s) } }
    }
    private func follow() {
        watch = Task {
            while !Task.isCancelled {
                let state = tor_state(), now: Phase = door == nil || state == 3 ? .failed : state == 2 ? .on : .connecting
                if now != phase { if now == .on { joined?() }; withAnimation(Motion.quick) { phase = now } }
                if now == .on || door == nil { return }
                try? await Task.sleep(for: .milliseconds(300))
            }
        }
    }
    private static func text<T>(_ t: T) -> String { withUnsafeBytes(of: t) { b in String(decoding: b.prefix { $0 != 0 }, as: UTF8.self) } }

    /// What the switch says under its name.
    var words: String {
        switch phase {
        case .off: "Hides your IP address. Pages load slower."
        case .connecting: "Connecting. The first time can take a minute."
        case .on: "Connected. Sites don’t see your IP address."
        case .failed: "Tor can’t connect right now. Aphelion keeps trying."
        }
    }
    /// Why a page didn't come, when that is because of Tor itself.
    var trouble: String? {
        switch phase {
        case .on: nil
        case .failed, .off: "Tor can’t connect right now. Aphelion keeps trying, and doesn’t use your own connection instead."
        case .connecting: "Tor is still connecting. Try again in a moment."
        }
    }

    // MARK: Ways around Tor

    /// The same switch as Apple's Lockdown Mode, for these tabs only. It takes away what opens its own connections (WebRTC) in every frame, also one a page has just made.
    static func harden(_ p: WKWebpagePreferences) { p.isLockdownModeEnabled = true }
    /// The same once more by hand, for the page itself.
    static let guardian = """
    (()=>{for(const k of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','RTCIceCandidate','WebTransport'])try{Object.defineProperty(window,k,{value:undefined,writable:false,configurable:false})}catch{}
    const m=document.createElement('meta');m.httpEquiv='x-dns-prefetch-control';m.content='off';const r=document.documentElement;if(r){r.append(m);m.remove()}})();
    """
    /// Direct audio and video files can be fetched by iOS itself instead of WebKit, so they stay off.
    /// And the phone's own addresses skip every proxy, so pages don't get to your phone or your network at all.
    static let rules: String = {
        let own = ["127", "0", "10"].map { $0 + #"\.[0-9]+\.[0-9]+\.[0-9]+[:/]"# } + [#"192\.168"#, #"169\.254"#, #"172\.1[6-9]"#, #"172\.2[0-9]"#, #"172\.3[01]"#].map { $0 + #"\.[0-9]+\.[0-9]+[:/]"# } + [#"\[::"#, #"\[f[cde]"#, #"localhost[:/]"#, #"[^/@:]*\.localhost[:/]"#, #"[^/@:]*\.local[:/]"#]
        let block = ["type": "block"], all = [["trigger": ["url-filter": "^https?://", "resource-type": ["media"]], "action": block]] + own.flatMap { h in ["", "[^/]*@"].map { ["trigger": ["url-filter": "^[a-z]+://\($0)\(h)"], "action": block] } }
        return String(decoding: try! JSONSerialization.data(withJSONObject: all, options: [.sortedKeys, .withoutEscapingSlashes]), as: UTF8.self)
    }()
}
