import SwiftUI
import WebKit

struct Problem: Equatable { let title: String, text: String, url: URL? }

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
    var webBack = false
    var webForward = false
    var secure = true
    /// The bar gets small while you read.
    var small = false
    var blocked = 0
    /// Your finger pulls the page down, and how far. Let go after `need`, and it loads again.
    var pulling = false
    var spun = false
    static let need = 74.0
    @ObservationIgnored private(set) var pulled = 0.0
    @ObservationIgnored private var held = false
    @ObservationIgnored private var armed = false
    @ObservationIgnored private var notch = 0
    /// The color at the top of the page.
    var top = Color.white
    var shot: UIImage?
    var group: UUID?
    /// When you last looked at it.
    @ObservationIgnored var used = Date.distantPast
    private(set) var web: WKWebView?
    @ObservationIgnored weak var browser: Browser?
    @ObservationIgnored private var fromHome: Bool
    @ObservationIgnored private var state: Any?
    @ObservationIgnored private var watches: [NSKeyValueObservation] = []
    @ObservationIgnored private var was: CGFloat = 0
    @ObservationIgnored private var moved: CGFloat = 0
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var seen: URL?
    /// The page has answered, but there is nothing on it yet.
    @ObservationIgnored private var waiting = false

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
        Task {
            await Blocker.shared.ready()
            guard mine == turn else { return }
            make().load(URLRequest(url: u))
        }
    }
    /// Brings a tab from an earlier time back to life.
    func wake() {
        guard web == nil, !atHome, let url else { return }
        if let state { let s = state; self.state = nil; Task { await Blocker.shared.ready(); make().interactionState = s } } else { go(url) }
    }
    func back() {
        guard let web, web.canGoBack else { if fromHome { waiting = false; web?.stopLoading(); leaving = false; loading = false; problem = nil; small = false; atHome = true }; return }
        problem = nil; web.goBack()
    }
    func forward() { if atHome { atHome = false; small = false; url = web?.url ?? url; if web == nil { wake() } } else { web?.goForward() } }
    func reload() { if problem != nil, let u = problem?.url ?? url { go(u) } else { web?.reload() } }
    func stop() { if waiting { reveal() }; turn += 1; web?.stopLoading(); loading = false; if leaving { leaving = false; url = web?.url } }

    /// Nothing to hear, and no camera or microphone in use.
    func quiet() async -> Bool {
        guard let web else { return true }
        if web.cameraCaptureState == .active || web.microphoneCaptureState == .active || web.fullscreenState != .notInFullscreen { return false }
        return await web.requestMediaPlaybackState() != .playing
    }
    /// Lets go of the page to save memory. It comes back where it was.
    func sleep() { guard let w = web else { return }; state = w.interactionState; drop() }
    func drop() {
        watches = []; painted = false
        web?.stopLoading(); web?.navigationDelegate = nil; web?.uiDelegate = nil; web?.configuration.userContentController.removeAllScriptMessageHandlers(); web?.removeFromSuperview(); web = nil
    }
    func picture() async {
        guard let web, !atHome, web.bounds.width > 0, web.window != nil, painted else { return }
        let c = WKSnapshotConfiguration(); c.afterScreenUpdates = false; c.snapshotWidth = NSNumber(value: Double(min(web.bounds.width, 400)))
        if let i = try? await web.takeSnapshot(configuration: c) { shot = i; browser?.keep(i, for: self) }
    }

    // MARK: The page

    @discardableResult private func make() -> WKWebView { if let web { return web }; return adopt(Self.settings(isPrivate)) }

    static func settings(_ isPrivate: Bool) -> WKWebViewConfiguration {
        let c = WKWebViewConfiguration()
        c.websiteDataStore = isPrivate ? Browser.privateStore : .default()
        c.applicationNameForUserAgent = "Version/26.0 Mobile/15E148 Safari/604.1"
        c.allowsInlineMediaPlayback = true; c.allowsPictureInPictureMediaPlayback = true; c.mediaTypesRequiringUserActionForPlayback = .audio
        c.preferences.isFraudulentWebsiteWarningEnabled = !isPrivate
        c.preferences.isElementFullscreenEnabled = true
        c.defaultWebpagePreferences.preferredHTTPSNavigationPolicy = .automaticFallbackToHTTP
        if #available(iOS 27, *) { c.defaultWebpagePreferences.globalPrivacyControlEnabled = true }
        return c
    }
    private static let script = Bundle.main.url(forResource: "page", withExtension: "js").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""

    /// `c` comes from WebKit when a page opens a new window, so both can talk to each other.
    @discardableResult func adopt(_ c: WKWebViewConfiguration) -> WKWebView {
        c.userContentController = WKUserContentController()
        c.userContentController.addUserScript(WKUserScript(source: Self.script, injectionTime: .atDocumentStart, forMainFrameOnly: false, in: .defaultClient))
        c.userContentController.add(Ear(self), contentWorld: .defaultClient, name: "aphelion")
        Blocker.shared.apply(browser?.prefs.shield ?? true, to: c.userContentController)
        let w = Web(frame: CGRect(x: 0, y: 0, width: 402, height: 812), configuration: c)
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
            w.observe(\.canGoBack) { [weak self] w, _ in MainActor.assumeIsolated { self?.webBack = w.canGoBack } },
            w.observe(\.canGoForward) { [weak self] w, _ in MainActor.assumeIsolated { self?.webForward = w.canGoForward } },
            w.observe(\.hasOnlySecureContent) { [weak self] w, _ in MainActor.assumeIsolated { self?.secure = w.url?.scheme != "http" } },
            w.scrollView.observe(\.contentOffset) { [weak self] s, _ in MainActor.assumeIsolated { if (s.superview as? Web)?.settling != true { self?.scrolled(s) } } },
        ]
        web = w
        return w
    }

    /// Pages that change their address without loading again count as visits too.
    private func moved(to u: URL?) {
        guard let u, !loading || painted, !atHome, u != url, ["http", "https"].contains(u.scheme ?? "") else { return }
        url = u; secure = u.scheme != "http"
        guard web?.isLoading == false else { return }
        let mine = u
        Task { try? await Task.sleep(for: .seconds(0.8)); if self.url == mine { self.remember() } }
    }
    private func remember() { guard !isPrivate, let u = web?.url, u != seen else { return }; seen = u; browser?.history.visit(u, web?.title ?? "") }

    private func scrolled(_ s: UIScrollView) {
        let y = s.contentOffset.y, d = y - was; was = y; pull(-y, s.isTracking && !s.isZooming)
        guard s.isTracking || s.isDecelerating, !atHome else { return }
        if y <= 8 || s.contentSize.height < s.bounds.height * 1.3 { moved = 0; if small { small = false }; return }
        if y > s.contentSize.height - s.bounds.height + s.contentInset.bottom - 4 { return }
        moved = d.sign == moved.sign ? moved + d : d
        if moved > 22, !small { small = true } else if moved < -30, small { small = false }
    }

    /// Every star that comes in is a small tick, and the last one a firm one: now you can let go.
    func pull(_ y: Double, _ finger: Bool) {
        if held, !finger, armed, !atHome { armed = false; held = false; spun = true; Feel.touch(0.9); reload() }
        held = finger; pulled = max(0, y)
        if finger, y > 3, !atHome, !spun { if !pulling { pulling = true; notch = 0 } } else if pulling, y <= 1 { pulling = false; armed = false }
        guard finger, pulling else { return }
        if pulled >= Self.need, !armed { armed = true; Feel.gathered() } else if pulled < Self.need - 12, armed { armed = false; Feel.touch(0.3) }
        let n = Int(pulled / Self.need * 7); if n != notch { if n > notch, n < 7 { Feel.gather(Double(n) / 7) }; notch = n }
    }

    func heard(_ body: Any) {
        guard let m = body as? [String], m.count == 2 || m.first == "failed" else {
            if let m = body as? [Any], m.first as? String == "failed", let f = m.last as? [String] { let n = Blocker.shared.count(f); if n > 0 { blocked += n; if !isPrivate { browser?.prefs.count(n) } } }
            return
        }
        if m[0] == "seen" { reveal() }
        if m[0] == "top" { paintTop(m[1]) }
    }
    private func paintTop(_ css: String) {
        let n = css.split { !"0123456789.".contains($0) }.compactMap { Double($0) }
        let c = n.count >= 3 ? Color(.sRGB, red: n[0] / 255, green: n[1] / 255, blue: n[2] / 255) : web?.underPageBackgroundColor.map { Color($0) } ?? .white
        if c != top { withAnimation(Motion.quick) { top = c } }
    }
    /// Whether the clock and battery should be dark.
    var topIsLight: Bool {
        guard !atHome, painted, problem == nil else { return false }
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
        if !["http", "https", "about", "data", "blob"].contains(u.scheme ?? "") {
            // Mail, phone and other apps: only when you tapped something, and you are asked first.
            if a.navigationType == .linkActivated || a.sourceFrame.isMainFrame { browser?.leave(for: u, from: w.url) }
            return (.cancel, p)
        }
        if a.shouldPerformDownload { return (.download, p) }
        if a.targetFrame?.isMainFrame == true { Blocker.shared.apply(browser?.blocks(u) ?? true, to: w.configuration.userContentController) }
        return (.allow, p)
    }
    func webView(_ w: WKWebView, decidePolicyFor r: WKNavigationResponse) async -> WKNavigationResponsePolicy {
        if let h = r.response as? HTTPURLResponse, h.value(forHTTPHeaderField: "Content-Disposition")?.lowercased().hasPrefix("attachment") == true { return .download }
        return r.canShowMIMEType ? .allow : .download
    }
    func webView(_ w: WKWebView, navigationAction a: WKNavigationAction, didBecome d: WKDownload) { Downloads.shared.take(d); stay() }
    func webView(_ w: WKWebView, navigationResponse r: WKNavigationResponse, didBecome d: WKDownload) { Downloads.shared.take(d); stay() }
    /// A download is not a page, so the tab stays where it was.
    private func stay() { leaving = false; loading = false; if let u = web?.url, painted { url = u } else if web?.url == nil || !painted { atHome = true; url = nil } }

    func webView(_ w: WKWebView, didCommit n: WKNavigation!) {
        url = w.url; title = w.title ?? ""; problem = nil; blocked = 0; small = false; was = 0; moved = 0; secure = w.url?.scheme != "http"
        if !painted { top = Look.bg }
        waiting = true
        if painted, !atHome { return reveal() }
        // The page says when there is something to see. If it says nothing, it is shown anyway.
        let mine = turn
        Task { try? await Task.sleep(for: .seconds(1.2)); if mine == self.turn, self.web === w { self.reveal() } }
    }
    private func reveal() {
        guard waiting else { return }
        waiting = false
        withAnimation(Motion.move) { painted = true; atHome = false; leaving = false }
        browser?.save()
    }
    func webView(_ w: WKWebView, didFinish n: WKNavigation!) {
        remember()
        Task { try? await Task.sleep(for: .seconds(0.5)); await self.picture() }
    }
    func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: any Error) { failed(e) }
    func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: any Error) { let c = (e as NSError).code; if c != NSURLErrorCancelled { loading = false } }
    func webViewWebContentProcessDidTerminate(_ w: WKWebView) { if browser?.current === self { w.reload() } else { sleep() } }

    private func failed(_ e: any Error) {
        let e = e as NSError
        guard e.code != NSURLErrorCancelled, !(e.domain == "WebKitErrorDomain" && [102, 204].contains(e.code)) else { return }
        let u = e.userInfo[NSURLErrorFailingURLErrorKey] as? URL ?? url
        withAnimation(Motion.move) { url = u; loading = false; leaving = false; atHome = false; small = false; problem = Problem(title: "Can’t open this page", text: Self.reason(e.code, Address.host(u)), url: u) }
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
            all += [UIAction(title: "Copy link") { _ in UIPasteboard.general.url = u }, UIAction(title: "Share") { _ in b.sharing = Shared(url: u) }]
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
