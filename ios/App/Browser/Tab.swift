import SwiftUI
import WebKit

struct Problem: Equatable {
    let title: String, text: String, url: URL?
    /// Where it stops, once Aphelion has looked. Before that, whether it is looking.
    var found: Reach.Verdict?, looking = false
    /// The page itself broke, not the way to it.
    var broken = false
    /// You blocked the name this page belongs to.
    var blocked: String?
}

/// WebKit lays itself out while your finger moves, and every time that puts a page you pull down back to its start. This keeps it under your finger.
final class Web: WKWebView {
    private(set) var settling = false
    override func layoutSubviews() {
        let s = scrollView, at = s.contentOffset; settling = s.isTracking && at.y < 0
        super.layoutSubviews()
        settling = false; if s.isTracking, at.y < 0, s.contentOffset != at { s.contentOffset = at }
    }
}

/// One tab: either Aphelion's home screen, or a web page.
@Observable final class Tab: NSObject, Identifiable {
    let id: UUID, isPrivate: Bool
    var url: URL?
    var title = ""
    var atHome: Bool
    var leaving = false
    var problem: Problem?
    var loading = false
    var progress = 0.0
    var painted = false
    /// Since when this is the tab in front.
    @ObservationIgnored var front = Date.distantPast
    var webBack = false
    var webForward = false
    var secure = true
    /// How far the bar has shrunk while you read, from 0 to 1. It goes along with your scrolling, and never stays halfway.
    private(set) var tight: CGFloat = 0
    var small: Bool { get { tight > 0.5 } set { let t: CGFloat = newValue ? 1 : 0; if tight != t { withAnimation(Motion.move) { tight = t } } } }
    @ObservationIgnored private var rest: Task<Void, Never>?
    var blocked = 0
    /// Your finger pulls the page down, and how far. Let go after `need`, and it loads again.
    var pulling = false
    /// Far enough that the clock stands in the sky, and not on the page.
    private(set) var lifted = false
    var spun = false
    static let need = 74.0
    @ObservationIgnored private(set) var pulled = 0.0
    /// The page glides back up. Where it is right now, only the screen knows.
    @ObservationIgnored private(set) var returning = false
    var depth: Double { returning ? max(0, Double(web?.layer.presentation()?.affineTransform().ty ?? 0)) : pulled }
    /// The sky behind the page: it moves along with every step, glides back up together with the page, and is told when that is over.
    @ObservationIgnored var slid: ((Double) -> Void)?
    @ObservationIgnored var glide: (() -> Void)?
    @ObservationIgnored var landed: (() -> Void)?
    @ObservationIgnored private var held = false
    @ObservationIgnored private(set) var armed = false
    @ObservationIgnored private var notch = 0
    /// The color at the top of the page.
    var top = Color.white
    /// The last picture of the page, as large as the screen. Only a few tabs keep theirs in memory.
    var shot: UIImage?
    /// The same, as large as a card among all tabs.
    var card: UIImage?
    var group: UUID?
    /// When you last looked at it.
    @ObservationIgnored var used = Date.distantPast
    private(set) var web: WKWebView?
    @ObservationIgnored weak var browser: Browser?
    @ObservationIgnored private var fromHome: Bool
    @ObservationIgnored private var state: Any?
    @ObservationIgnored private var watches: [NSKeyValueObservation] = []
    @ObservationIgnored private var was: CGFloat = 0
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var gap: UIColor?
    @ObservationIgnored private var seen: URL?
    /// The page has answered, but there is nothing on it yet.
    @ObservationIgnored private var waiting = false
    /// When this page crashed lately.
    @ObservationIgnored private var broke: [Date] = []

    init(id: UUID = UUID(), isPrivate: Bool = false, url: URL? = nil, title: String = "", fromHome: Bool = true) { self.id = id; self.isPrivate = isPrivate; self.url = url; self.title = title; atHome = url == nil; self.fromHome = fromHome }

    var name: String { if atHome { return isPrivate ? "New private tab" : "New tab" }; if let w = url.flatMap(Address.words) { return w }; return title.isEmpty ? Address.host(url) : title }
    var canBack: Bool { !atHome && (webBack || fromHome) }
    var canForward: Bool { atHome ? web?.url != nil || state != nil : webForward }
    var host: String { Address.host(url) }

    // MARK: Going places

    func go(_ u: URL) {
        problem = nil; url = u; seen = nil
        if atHome { leaving = true }
        loading = true; progress = 0.05; small = false; turn += 1
        let mine = turn
        #if DEBUG
        asked = CACurrentMediaTime()
        #endif
        Task {
            await Blocker.shared.ready()
            guard mine == turn else { return }
            // Without this list a page could go around Tor.
            if tor, Blocker.shared.guardian == nil { return failed(URLError(.cannotConnectToHost, userInfo: [NSURLErrorFailingURLErrorKey: u]) as NSError) }
            let w = make(); dress(u); w.load(URLRequest(url: u))
        }
    }
    /// Brings a tab from an earlier time back to life.
    func wake() {
        guard web == nil, !atHome, let url else { return }
        let mine: Any?, kept = browser?.trail(self); mine = state ?? kept; let disk = state == nil; state = nil
        guard let mine else { return go(url) }
        turn += 1; let now = turn
        Task {
            await Blocker.shared.ready()
            guard now == turn, web == nil else { return }
            if tor, Blocker.shared.guardian == nil { return go(url) }
            let w = make(); dress(url); w.interactionState = mine
            // After an update of iOS, WebKit may not know its own old notes. Then the page itself has to do.
            guard let here = w.backForwardList.currentItem?.url else { return go(url) }
            if disk, here != url { w.load(URLRequest(url: url)) }
        }
    }
    /// Where you have been in this tab, and how far down on each page. Never for private tabs.
    var trail: Data? { isPrivate || atHome || muted ? nil : (web.map(\.interactionState) ?? state) as? Data }
    /// You deleted your history. This page still remembers how it got here, but nobody writes it down any more.
    @ObservationIgnored private var muted = false
    func forget() { state = nil; muted = web != nil }
    func back() {
        guard let web, web.canGoBack else { if fromHome { waiting = false; web?.stopLoading(); leaving = false; loading = false; problem = nil; small = false; atHome = true }; return }
        problem = nil; web.goBack()
    }
    func forward() { if atHome { atHome = false; small = false; url = web?.url ?? url; if web == nil { wake() } } else { web?.goForward() } }
    func reload() { broke = []; if problem != nil, let u = problem?.url ?? url { go(u) } else { web?.reload() } }
    /// Another kind of page from the same address: a phone's or a computer's.
    func again() { guard let web, var u = web.url ?? url else { return }; if browser?.desktop(u, self) == true { u = Address.wide(u) }; dress(u); web.load(URLRequest(url: u, cachePolicy: .reloadIgnoringLocalCacheData)) }
    /// As a phone, or as a computer. A site looks at the name the browser gives itself.
    @discardableResult private func dress(_ u: URL) -> Bool { let on = browser?.desktop(u, self) == true, name = on ? Self.computer : nil; guard let web, web.customUserAgent ?? "" != name ?? "" else { return false }; web.customUserAgent = name; return true }
    private static let computer = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    /// As large as you chose for this site.
    func fit() { guard let web else { return }; let n = browser?.size(web.url ?? url, self) ?? 100; if n != 100 || fitted != 100 { web.evaluateJavaScript(Self.sized(n), in: nil, in: .defaultClient) }; fitted = n }
    @ObservationIgnored private var fitted = 100
    /// Only the words grow, and the page makes room for them. WebKit's own zoom makes them smaller again on a phone.
    private static func sized(_ n: Int) -> String { "(()=>{const f=()=>{for(const e of [document.documentElement,document.body])if(e){if(\(n)===100)e.style.removeProperty('-webkit-text-size-adjust');else e.style.setProperty('-webkit-text-size-adjust','\(n)%','important')}};f();if(document.readyState==='loading')addEventListener('DOMContentLoaded',f,{once:true})})()" }
    /// What runs beside every page. The size of the text is part of it, so a page never starts out in the wrong one.
    @ObservationIgnored private var written = 0
    private func write(_ n: Int, _ c: WKUserContentController) {
        guard n != written else { return }; written = n; c.removeAllUserScripts()
        c.addUserScript(WKUserScript(source: Self.script, injectionTime: .atDocumentStart, forMainFrameOnly: false, in: .defaultClient))
        if n != 100 { c.addUserScript(WKUserScript(source: Self.sized(n), injectionTime: .atDocumentStart, forMainFrameOnly: true, in: .defaultClient)) }
        if tor { c.addUserScript(WKUserScript(source: Onion.guardian, injectionTime: .atDocumentStart, forMainFrameOnly: false, in: .page)) }
    }
    func stop() { if waiting { reveal() }; turn += 1; web?.stopLoading(); loading = false; if leaving { leaving = false; url = web?.url } }

    /// Nothing to hear, and no camera or microphone in use.
    func quiet() async -> Bool {
        guard let web else { return true }
        if web.cameraCaptureState == .active || web.microphoneCaptureState == .active || web.fullscreenState != .notInFullscreen { return false }
        if await web.requestMediaPlaybackState() == .playing { return false }
        // Something you typed and haven't sent yet would be lost.
        return (try? await web.evaluateJavaScript(Self.typed, in: nil, contentWorld: .defaultClient)) as? Bool != true
    }
    private static let typed = "[...document.querySelectorAll('input,textarea')].some(e=>!/^(hidden|submit|button|checkbox|radio|range|color|reset|image)$/.test(e.type)&&e.value!==e.defaultValue&&e.value.length>2)"
    /// Lets go of the page to save memory. It comes back where it was.
    func sleep() { guard let w = web else { return }; browser?.track(self); state = muted ? nil : w.interactionState; drop() }
    func drop() {
        watches = []; painted = false
        web?.stopLoading(); web?.navigationDelegate = nil; web?.uiDelegate = nil; web?.configuration.userContentController.removeAllScriptMessageHandlers(); web?.removeFromSuperview(); web = nil
    }
    /// Empty again, with nothing left to go back or forward to.
    func clear() { turn += 1; drop(); state = nil; url = nil; title = ""; problem = nil; loading = false; leaving = false; atHome = true; webBack = false; webForward = false; shot = nil; card = nil }
    func picture() async {
        // WebKit has not drawn a page that just came to the front. Its picture would be black.
        let early = front.timeIntervalSinceNow + 0.35
        if early > 0 { if shot != nil { return }; try? await Task.sleep(for: .seconds(early)) }
        guard let web, !atHome, web.bounds.width > 0, web.window != nil, painted else { return }
        let c = WKSnapshotConfiguration(); c.afterScreenUpdates = false; c.snapshotWidth = NSNumber(value: Double(min(web.bounds.width, 400)))
        if let i = try? await web.takeSnapshot(configuration: c) { shot = i; browser?.keep(i, for: self); card = await Browser.little(i) }
    }

    // MARK: The page

    @discardableResult private func make() -> WKWebView {
        if let web { return web }
        if !isPrivate, let s = Self.spare { Self.spare = nil; Task { try? await Task.sleep(for: .seconds(1.5)); Self.stock() }; return adopt(s.configuration, s) }
        return adopt(Self.settings(isPrivate, tor: tor))
    }
    /// An empty page that is made beforehand, so opening a site never waits for one. Only for normal tabs.
    private static var spare: Web?
    static func stock() { guard spare == nil else { return }; let c = settings(false); c.userContentController = WKUserContentController(); spare = blank(c) }
    static func unstock() { spare = nil }
    private static func blank(_ c: WKWebViewConfiguration) -> Web { Web(frame: CGRect(x: 0, y: 0, width: max(320, Frame.stage.size.width), height: max(480, Frame.stage.size.height - Frame.stage.safe.top)), configuration: c) }

    /// This tab goes through Tor.
    var tor: Bool { isPrivate && browser?.prefs.tor == true }

    static func settings(_ isPrivate: Bool, tor: Bool = false) -> WKWebViewConfiguration {
        let c = WKWebViewConfiguration()
        c.websiteDataStore = isPrivate ? Browser.privateStore(tor: tor) : .default()
        c.applicationNameForUserAgent = "Version/26.0 Mobile/15E148 Safari/604.1"
        c.allowsInlineMediaPlayback = true; c.allowsPictureInPictureMediaPlayback = true; c.mediaTypesRequiringUserActionForPlayback = .audio
        c.preferences.isFraudulentWebsiteWarningEnabled = !isPrivate
        c.preferences.isElementFullscreenEnabled = true
        c.defaultWebpagePreferences.preferredHTTPSNavigationPolicy = .automaticFallbackToHTTP
        if #available(iOS 27, *) { c.defaultWebpagePreferences.globalPrivacyControlEnabled = true }
        if tor { Onion.harden(c.defaultWebpagePreferences) }
        return c
    }
    private static let script = Bundle.main.url(forResource: "page", withExtension: "js").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""

    /// `c` comes from WebKit when a page opens a new window, so both can talk to each other.
    @discardableResult func adopt(_ c: WKWebViewConfiguration, _ made: Web? = nil) -> WKWebView {
        if made == nil { c.userContentController = WKUserContentController() }
        muted = false; written = 0; write(browser?.size(url, self) ?? 100, c.userContentController)
        c.userContentController.add(Ear(self), contentWorld: .defaultClient, name: "aphelion")
        guarded = nil; protect(browser?.prefs.shield ?? true, c.userContentController)
        let w = made ?? Self.blank(c)
        w.navigationDelegate = self; w.uiDelegate = self; w.allowsBackForwardNavigationGestures = true; w.isFindInteractionEnabled = true; w.allowsLinkPreview = true
        w.scrollView.contentInsetAdjustmentBehavior = .never; w.scrollView.automaticallyAdjustsScrollIndicatorInsets = false
        w.backgroundColor = UIColor(Look.bg)
        #if DEBUG
        w.isInspectable = true
        #endif
        watches = [
            w.observe(\.title) { [weak self] w, _ in MainActor.assumeIsolated { guard let self, let t = w.title, !t.isEmpty else { return }; self.title = t; if !self.isPrivate, let u = w.url { self.browser?.history.name(u, t) } } },
            w.observe(\.url) { [weak self] w, _ in MainActor.assumeIsolated { self?.moved(to: w.url) } },
            w.observe(\.isLoading) { [weak self] w, _ in MainActor.assumeIsolated { self?.loading = w.isLoading } },
            w.observe(\.estimatedProgress) { [weak self] w, _ in MainActor.assumeIsolated { self?.progress = max(0.05, w.estimatedProgress) } },
            w.observe(\.underPageBackgroundColor) { [weak self] _, _ in MainActor.assumeIsolated { self?.follow() } },
            w.observe(\.canGoBack) { [weak self] w, _ in MainActor.assumeIsolated { self?.webBack = w.canGoBack } },
            w.observe(\.canGoForward) { [weak self] w, _ in MainActor.assumeIsolated { self?.webForward = w.canGoForward } },
            w.observe(\.hasOnlySecureContent) { [weak self] w, _ in MainActor.assumeIsolated { self?.secure = w.url?.scheme != "http" } },
            w.scrollView.observe(\.contentOffset) { [weak self] s, _ in MainActor.assumeIsolated { if (s.superview as? Web)?.settling != true { self?.scrolled(s) } } },
        ]
        web = w
        return w
    }

    /// Which lists this page has. Handing them over again takes time, so that only happens when something has changed.
    private struct Guard: Equatable { let on: Bool, tor: Bool, made: Int }
    @ObservationIgnored private var guarded: Guard?
    private func protect(_ on: Bool, _ c: WKUserContentController) {
        let g = Guard(on: on, tor: tor, made: Blocker.shared.made); guard g != guarded else { return }
        guarded = g; Blocker.shared.apply(on, tor: tor, to: c)
    }

    /// Pages that change their address without loading again count as visits too.
    private func moved(to u: URL?) {
        guard let u, !loading || painted, !atHome, u != url, ["http", "https"].contains(u.scheme ?? "") else { return }
        url = u; secure = u.scheme != "http"
        guard web?.isLoading == false else { return }
        let mine = u
        Task { try? await Task.sleep(for: .seconds(0.8)); if self.url == mine { self.remember(); self.browser?.track(self) } }
    }
    private func remember() { guard !isPrivate, let u = web?.url, u != seen else { return }; seen = u; browser?.history.visit(u, web?.title ?? "") }

    #if DEBUG
    @ObservationIgnored private var asked = 0.0
    /// The bar as small as if you had scrolled that far.
    func squeeze(_ v: CGFloat) { tight = v }
    /// A rehearsal pulls the page itself.
    @ObservationIgnored var rehearsing = false
    #endif
    private func scrolled(_ s: UIScrollView) {
        #if DEBUG
        if rehearsing { return }
        #endif
        let y = s.contentOffset.y, d = y - was; let far = was < 60; was = y; if far != (y < 60) { paintGap() }; pull(-y, s.isTracking && !s.isZooming)
        guard s.isTracking || s.isDecelerating, !atHome else { return }
        if s.contentSize.height < s.bounds.height * 1.3 { small = false; return }
        if y > s.contentSize.height - s.bounds.height + s.contentInset.bottom - 4 { return }
        let t = Self.tight(tight, moved: d, at: y); if t != tight { tight = t }
        guard t > 0, t < 1, rest == nil else { return }
        rest = Task { [weak self] in
            while let s = self?.web?.scrollView, s.isTracking || s.isDecelerating { try? await Task.sleep(for: .milliseconds(40)) }
            guard let self else { return }; rest = nil; if tight > 0, tight < 1 { let t = tight; withAnimation(Motion.quick) { self.tight = t > 0.5 ? 1 : 0 } }
        }
    }
    /// How far you scroll until the bar is small.
    static let shrink: CGFloat = 76
    /// The bar goes exactly as far as the page. Close to the top it opens with it.
    static func tight(_ was: CGFloat, moved d: CGFloat, at y: CGFloat) -> CGFloat { max(0, min(1, (y - 8) / shrink, was + d / shrink)) }

    /// The stars gather in small ticks that come closer together. Then they click into a line: now you can let go.
    func pull(_ y: Double, _ finger: Bool) {
        guard !returning else { return }
        if held, !finger, armed, !atHome { armed = false; held = false; spun = true; if lifted { lifted = false }; Feel.away(); comeBack(); reload(); if returning { return } }
        held = finger; pulled = max(0, y)
        if finger, y > 3, !atHome { if !pulling { pulling = true; notch = 0; if spun { spun = false }; Feel.ready() } } else if pulling, y <= 1 { pulling = false; armed = false }
        slid?(pulling ? pulled : 0)
        // The moment you let go the page is on its way back.
        if lifted != (finger && pulling && y > 7) { lifted.toggle() }
        guard finger, pulling else { return }
        if pulled >= Self.need, !armed { armed = true; Feel.locked() } else if pulled < Self.need - 12, armed { armed = false; Feel.touch(0.45) }
        let n = Int(pow(pulled / Self.need, 1.7) * 10); if n != notch { if n > notch, n < 10 { Feel.gather(Double(n) / 10) }; notch = n }
    }

    /// WebKit puts a page that starts to load at its top at once. So the page goes there, but is drawn where your finger left it, and glides up from there.
    private func comeBack() {
        guard let web, pulled > 1 else { return }
        let s = web.scrollView, under = web.superview; returning = true; under?.backgroundColor = UIColor(top); web.transform = CGAffineTransform(translationX: 0, y: pulled); s.setContentOffset(CGPoint(x: s.contentOffset.x, y: 0), animated: false)
        UIView.animate(springDuration: 0.52, bounce: 0, options: .allowUserInteraction) { web.transform = .identity; self.glide?() } completion: { [weak self] _ in guard let self else { return }; returning = false; pulled = 0; pulling = false; landed?(); under?.backgroundColor = UIColor(Look.bg) }
    }

    func heard(_ body: Any) {
        guard let m = body as? [String], m.count == 2 || m.first == "failed" else {
            if let m = body as? [Any], m.first as? String == "failed", let f = m.last as? [String] { let n = Blocker.shared.count(f); if n > 0 { blocked += n; if !isPrivate { browser?.prefs.count(n) } } }
            return
        }
        if m[0] == "seen" { reveal() }
        // While you pull there is nothing at the top of the page, and it says so. A color that comes in then is a new page's, and it is said only once.
        if m[0] == "top", !pulling || !m[1].isEmpty { paintTop(m[1]) }
    }
    private func paintTop(_ css: String) {
        let n = css.split { !"0123456789.".contains($0) }.compactMap { Double($0) }
        // A page without a color of its own gets the one WebKit draws under it. While it bounces there is nothing at the top either, so that doesn't count.
        guard n.count >= 3 else { if was >= 0 { bare = true; paintGap(); follow() }; return }
        bare = false; tint(Color(.sRGB, red: n[0] / 255, green: n[1] / 255, blue: n[2] / 255)); paintGap()
    }
    /// WebKit knows its color a moment after the page is there, and says when it changes.
    private func follow() { if bare, let c = web?.underPageBackgroundColor { tint(Color(c)) } }
    private func tint(_ c: Color) { if c != top { withAnimation(Motion.quick) { top = c }; if returning { web?.superview?.backgroundColor = UIColor(c) } } }
    @ObservationIgnored private var bare = false
    /// The gap above a page that you pull down has the color of its top. Further down the page has its own again.
    private func paintGap() { let c = was < 60 && !bare ? UIColor(top) : nil; if gap != c { gap = c; web?.underPageBackgroundColor = c } }
    /// Whether the clock and battery should be dark.
    var topIsLight: Bool {
        guard !atHome, painted, problem == nil, !lifted else { return false }
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0; UIColor(top).getRed(&r, green: &g, blue: &b, alpha: nil)
        return 0.299 * r + 0.587 * g + 0.114 * b > 0.55
    }
}

/// WebKit holds on to whoever listens, so a weak stand-in listens for the tab.
private final class Ear: NSObject, WKScriptMessageHandler {
    weak var tab: Tab?
    init(_ t: Tab) { tab = t }
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) { tab?.heard(m.body) }
}

extension Tab: WKNavigationDelegate {
    func webView(_ w: WKWebView, decidePolicyFor a: WKNavigationAction, preferences p: WKWebpagePreferences) async -> (WKNavigationActionPolicy, WKWebpagePreferences) {
        guard let u = a.request.url else { return (.cancel, p) }
        if tor { Onion.harden(p) }
        if !["http", "https", "about", "data", "blob"].contains(u.scheme ?? "") {
            // Mail, phone and other apps: only when you tapped something, and you are asked first.
            if a.navigationType == .linkActivated || a.sourceFrame.isMainFrame { browser?.leave(for: u, from: w.url) }
            return (.cancel, p)
        }
        if a.shouldPerformDownload { return (.download, p) }
        #if HANDLES
        if a.targetFrame?.isMainFrame == true, let n = Handles.whose(u), Handles.shared.blocks(n) { shunned(n, u); return (.cancel, p) }
        #endif
        if a.targetFrame?.isMainFrame == true {
            // On the way to a site that you want differently: under the other name from the start.
            if dress(u), (a.request.httpMethod ?? "GET") == "GET", a.navigationType != .backForward { w.load(a.request); return (.cancel, p) }
            p.preferredContentMode = browser?.desktop(u, self) == true ? .desktop : .recommended
        }
        if a.targetFrame?.isMainFrame == true { protect(browser?.blocks(u) ?? true, w.configuration.userContentController); write(browser?.size(u, self) ?? 100, w.configuration.userContentController) }
        return (.allow, p)
    }
    func webView(_ w: WKWebView, decidePolicyFor r: WKNavigationResponse) async -> WKNavigationResponsePolicy {
        if let h = r.response as? HTTPURLResponse, h.value(forHTTPHeaderField: "Content-Disposition")?.lowercased().hasPrefix("attachment") == true { return .download }
        return r.canShowMIMEType ? .allow : .download
    }
    func webView(_ w: WKWebView, navigationAction a: WKNavigationAction, didBecome d: WKDownload) { Downloads.shared.take(d, from: w, isPrivate); stay() }
    func webView(_ w: WKWebView, navigationResponse r: WKNavigationResponse, didBecome d: WKDownload) { Downloads.shared.take(d, from: w, isPrivate); stay() }
    /// A download is not a page, so the tab stays where it was.
    private func stay() { leaving = false; loading = false; if let u = web?.url, painted { url = u } else if web?.url == nil || !painted { atHome = true; url = nil } }

    func webView(_ w: WKWebView, didCommit n: WKNavigation!) {
        url = w.url; title = w.title ?? ""; problem = nil; blocked = 0; small = false; was = 0; secure = w.url?.scheme != "http"
        if !painted { top = Look.bg }
        fit()
        waiting = true
        if painted, !atHome { return reveal() }
        // The page says when there is something to see. If it says nothing, it is shown anyway.
        let mine = turn
        Task { try? await Task.sleep(for: .seconds(1.2)); if mine == self.turn, self.web === w { self.reveal() } }
    }
    private func reveal() {
        guard waiting else { return }
        waiting = false
        #if DEBUG
        NSLog("HB page there after %.0f ms", (CACurrentMediaTime() - asked) * 1000)
        #endif
        withAnimation(Motion.move) { painted = true; atHome = false; leaving = false }
        browser?.save()
    }
    func webView(_ w: WKWebView, didFinish n: WKNavigation!) {
        remember(); browser?.track(self); let mine = turn, u = url
        Task { try? await Task.sleep(for: .seconds(0.5)); await self.picture(); if !self.isPrivate, let h = self.web?.url.map(Address.host), self.browser?.prefs.favorites.contains(where: { Address.host($0.url) == h }) == true, let w = self.web { await SiteIcons.shared.learn(from: w, h) }; try? await Task.sleep(for: .seconds(1)); if mine == self.turn, u == self.url { self.browser?.praise(self) } }
    }
    #if HANDLES
    /// Someone whose page you don't want to see. It isn't even asked for.
    private func shunned(_ n: String, _ u: URL) { waiting = false; withAnimation(Motion.move) { url = u; loading = false; leaving = false; atHome = false; small = false; problem = Problem(title: "You blocked @\(n)", text: "Aphelion doesn’t show this page.", url: u, blocked: n) } }
    #endif
    func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: any Error) { failed(e) }
    func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: any Error) { let c = (e as NSError).code; if c != NSURLErrorCancelled { loading = false } }
    func webViewWebContentProcessDidTerminate(_ w: WKWebView) {
        guard browser?.current === self else { return sleep() }
        guard broke(at: .now) else { w.reload(); return }
        turn += 1; waiting = false; w.stopLoading()
        withAnimation(Motion.move) { loading = false; leaving = false; atHome = false; small = false; problem = Problem(title: "This page keeps crashing", text: "Aphelion has stopped loading it.", url: url, broken: true) }
    }
    /// Once or twice it is loaded again without a word. The third time within a minute it is enough.
    func broke(at now: Date) -> Bool { broke = broke.filter { now.timeIntervalSince($0) < 60 } + [now]; return broke.count > 2 }

    private func failed(_ e: any Error) {
        let e = e as NSError
        guard e.code != NSURLErrorCancelled, !(e.domain == "WebKitErrorDomain" && [102, 204].contains(e.code)) else { return }
        let u = e.userInfo[NSURLErrorFailingURLErrorKey] as? URL ?? url
        withAnimation(Motion.move) { url = u; loading = false; leaving = false; atHome = false; small = false; problem = Problem(title: "Can’t open this page", text: why(e.code, Address.host(u)), url: u) }
        look(e.code, u)
    }
    private func why(_ code: Int, _ host: String) -> String {
        guard tor else { return Self.reason(code, host) }
        return Reach.own(host) ? "Tor doesn’t reach your own network.\nOpen it in a normal tab instead." : Onion.shared.trouble ?? Self.reason(code, host)
    }
    /// Is it the Wi-Fi, the internet provider or the site?
    private func look(_ code: Int, _ u: URL?) {
        guard !tor, Reach.helps(code, Address.host(u)) else { return }
        let mine = turn; problem?.looking = true
        Task { let v = await Reach.check(); if mine == turn, problem?.looking == true { withAnimation(Motion.move) { problem?.looking = false; problem?.found = v } } }
    }
    static func reason(_ code: Int, _ host: String) -> String {
        switch code {
        case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed: "Your iPhone is not connected to the internet."
        case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed: "There is no site at \(host)."
        case NSURLErrorTimedOut: "\(host) took too long to answer."
        case NSURLErrorServerCertificateUntrusted, NSURLErrorServerCertificateHasBadDate, NSURLErrorServerCertificateHasUnknownRoot, NSURLErrorServerCertificateNotYetValid, NSURLErrorSecureConnectionFailed: "The connection to \(host) is not secure.\nSomeone could be listening."
        case NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost: "\(host) is not answering."
        default: "\(host) could not be opened."
        }
    }
}

extension Tab: WKUIDelegate {
    func webView(_ w: WKWebView, createWebViewWith c: WKWebViewConfiguration, for a: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        browser?.open(from: self, with: c)
    }
    func webViewDidClose(_ w: WKWebView) { browser?.close(self) }

    private func say(_ text: String, _ w: WKWebView, field: String? = nil, cancel: Bool, done: @escaping (String?) -> Void) {
        guard let top = UIViewController.top, let b = browser, b.current === self, !(isPrivate && b.sealed) else { return done(nil) }
        let a = UIAlertController(title: host, message: text, preferredStyle: .alert)
        if let field { a.addTextField { $0.text = field } }
        if cancel { a.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in done(nil) }) }
        a.addAction(UIAlertAction(title: "OK", style: .default) { [weak a] _ in done(a?.textFields?.first?.text ?? "") })
        top.present(a, animated: true)
    }
    func webView(_ w: WKWebView, runJavaScriptAlertPanelWithMessage m: String, initiatedByFrame f: WKFrameInfo) async { await withCheckedContinuation { c in say(m, w, cancel: false) { _ in c.resume() } } }
    func webView(_ w: WKWebView, runJavaScriptConfirmPanelWithMessage m: String, initiatedByFrame f: WKFrameInfo) async -> Bool { await withCheckedContinuation { c in say(m, w, cancel: true) { c.resume(returning: $0 != nil) } } }
    func webView(_ w: WKWebView, runJavaScriptTextInputPanelWithPrompt m: String, defaultText d: String?, initiatedByFrame f: WKFrameInfo) async -> String? { await withCheckedContinuation { c in say(m, w, field: d ?? "", cancel: true) { c.resume(returning: $0) } } }

    func webView(_ w: WKWebView, contextMenuConfigurationFor e: WKContextMenuElementInfo) async -> UIContextMenuConfiguration? {
        guard let u = e.linkURL, ["http", "https"].contains(u.scheme ?? "") else { return nil }
        return UIContextMenuConfiguration(actionProvider: { [weak self] _ in
            guard let self, let b = self.browser else { return nil }
            var all = [UIAction(title: "Open in new tab") { _ in b.newTab(private: self.isPrivate, url: u, behind: true) }]
            if !self.isPrivate { all.append(UIAction(title: "Open in private tab") { _ in b.newTab(private: true, url: u) }) }
            all += [UIAction(title: "Copy link") { _ in UIPasteboard.general.url = u }, UIAction(title: "Share") { _ in b.sharing = Shared(url: u, quiet: self.isPrivate) }]
            return UIMenu(children: all)
        })
    }
}

extension UIViewController {
    static var top: UIViewController? {
        var v = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.rootViewController
        while let n = v?.presentedViewController { v = n }
        return v
    }
}
