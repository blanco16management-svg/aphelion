import SwiftUI

struct Root: View {
    @Bindable var browser: Browser
    let stage: Stage
    /// The keyboard is up for the bar, not for a page. True until it is gone again, so the bar rides down with it.
    @State private var ours = false

    var body: some View {
        GeometryReader { g in
            let full = CGSize(width: g.size.width + g.safeAreaInsets.leading + g.safeAreaInsets.trailing, height: g.size.height + g.safeAreaInsets.top + g.safeAreaInsets.bottom)
            ZStack {
                Look.bg
                // Behind the lock there is nothing at all, also not for VoiceOver.
                if !locked {
                    ZStack {
                        if stage.overview { Overview(browser: browser, stage: stage) }
                        sheet(full)
                    }
                    .transition(.identity)
                }
                if locked { Locked(browser: browser, stage: stage).transition(.asymmetric(insertion: .identity, removal: .opacity.combined(with: .scale(scale: 1.04)))) }
            }
            .frame(width: full.width, height: full.height)
            .ignoresSafeArea()
            .onChange(of: full, initial: true) { stage.size = full; stage.safe = g.safeAreaInsets }
            .onChange(of: g.safeAreaInsets) { stage.safe = g.safeAreaInsets }
        }
        .ignoresSafeArea(.keyboard)
        .veiled(covered)
        // Built before it shows, so nothing stands still when it comes in.
        .overlay { if stage.barred, !locked {
            let on = stage.intro == nil && stage.opened
            Under(stage: stage) { over }
                .opacity(on ? 1 : 0).offset(y: on || Motion.calm ? 0 : 36).animation(.smooth(duration: 0.6).delay(stage.arriving ? 0.5 : 0), value: on)
                .allowsHitTesting(on && !stage.drawn)
                .veiled(!on || stage.drawn || covered)
        } }
        .overlay { if stage.barred { Halo(browser: browser, stage: stage) } }
        .overlay { if !locked, stage.intro == nil { Drawer(browser: browser, stage: stage).veiled(covered) } }
        .overlay { if browser.speeding { SpeedTest(browser: browser, stage: stage).ignoresSafeArea().transition(.opacity) } }
        .overlay { if stage.intro != nil { Intro(browser: browser, stage: stage).transition(.opacity) } }
        #if HANDLES
        .overlay { if let n = browser.naming { HandleScreen(browser: browser, stage: stage, how: n) { stage.named($0, browser) }.transition(.opacity) } }
        .sheet(item: $browser.reporting) { ReportName(name: $0.name) }
        #endif
        .onAppear { stage.first = { stage.enter() } }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .sheet(item: $browser.sharing) { ShareSheet(url: $0.url, quiet: $0.quiet).presentationDetents([.medium, .large]) }
        .alert("Open another app?", isPresented: Binding { browser.leaving != nil } set: { if !$0 { browser.leaving = nil } }, presenting: browser.leaving) { u in
            Button("Open") { UIApplication.shared.open(u) }
            Button("Cancel", role: .cancel) {}
        } message: { u in Text("This link leaves Aphelion.\n\(u.scheme ?? "")") }
    }

    private var locked: Bool { browser.isPrivate && browser.sealed }
    /// Something lies over all of it: the setup, the speed test, or choosing a name. VoiceOver must not read what is behind.
    private var covered: Bool {
        #if HANDLES
        if browser.naming != nil { return true }
        #endif
        return stage.intro != nil || browser.speeding
    }

    /// The page you are on, and the ones beside it while you swipe.
    private func sheet(_ size: CGSize) -> some View {
        ZStack {
            Face(browser: browser, stage: stage, tab: browser.current, size: size).overlay { Color.white.opacity(browser.current.atHome ? Card.lift * stage.t : 0).allowsHitTesting(false) }.offset(x: stage.slide)
            if stage.slide != 0 {
                let next = browser.place + (stage.slide < 0 ? 1 : -1), l = browser.list
                if l.indices.contains(next) { Picture(tab: l[next], stage: stage, shot: l[next].shot ?? l[next].card).frame(width: size.width, height: size.height).clipped().offset(x: stage.slide + (stage.slide < 0 ? 1 : -1) * (size.width + 14)) }
                else if next >= l.count, !browser.current.atHome { HomePicture(stage: stage, isPrivate: browser.isPrivate).offset(x: stage.slide + size.width + 14) }
            }
        }
        .modifier(Shrink(t: stage.t, x: stage.pull.width, y: stage.pull.height, size: size, to: stage.rect(stage.from ?? browser.place)))
        // On its way back the page already takes your finger.
        .opacity(stage.settled ? 0 : 1).allowsHitTesting(!stage.there)
    }

    /// The bar, and what you see while you type.
    private var over: some View {
        ZStack(alignment: .bottom) {
            if browser.typing { Color.clear.contentShape(.rect).onTapGesture { withAnimation(Motion.move) { browser.typing = false } } }
            VStack(spacing: 12) {
                if let n = browser.note, browser.probing || Island.place(stage.size, stage.safe.top) == nil { Text(n.text).inter(15, 510, Look.mid).padding(.horizontal, 18).frame(height: 38).background(Look.card2, in: .capsule).transition(.opacity.combined(with: .offset(y: 8))) }
                Bar(browser: browser, stage: stage)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .ignoresSafeArea(.keyboard, edges: browser.typing || ours ? [] : .bottom)
        .onChange(of: browser.typing) { if browser.typing { ours = true } else { Task { try? await Task.sleep(for: .seconds(1.2)); if !browser.typing { ours = false } } } }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidHideNotification)) { _ in if !browser.typing { ours = false } }
    }
}

/// What a tab shows: the home screen, a page, or why there is no page.
struct Face: View {
    let browser: Browser, stage: Stage, tab: Tab, size: CGSize
    @State private var covered: UUID?
    /// The middle of the galaxy, where a page goes when you leave it.
    private var core: CGRect { let p = (tab.isPrivate ? stage.seats.quiet : stage.seats.home).spot; return CGRect(x: p.x - 16, y: p.y - 24, width: 32, height: 48) }
    var body: some View {
        ZStack {
            Home(browser: browser, stage: stage, tab: tab, size: size)
                .opacity(tab.atHome ? 1 : 0).allowsHitTesting(tab.atHome)
            // Already there while you wait on the home screen, so the page can get ready behind it.
            if !tab.atHome || tab.leaving {
                VStack(spacing: 0) {
                    Strip(color: tab.top).frame(height: stage.safe.top)
                    PageHost(web: tab.web, below: stage.safe.bottom + 72).padding(.leading, stage.safe.leading).padding(.trailing, stage.safe.trailing)
                }
                .background(tab.top)
                .modifier(Bloom(t: tab.painted && !tab.atHome ? 1 : 0, from: stage.origin ?? stage.plate, size: size)).allowsHitTesting(!tab.atHome).accessibilityHidden(tab.atHome)
                .transition(.asymmetric(insertion: .identity, removal: .modifier(active: Bloom(t: 0, from: core, size: size), identity: Bloom(t: 1, from: core, size: size))))
            }
            if !tab.atHome {
                if let s = tab.shot ?? tab.card, tab.problem == nil, !tab.painted || covered == tab.id { Shot(image: s, tab: tab, safe: stage.safe.top) }
                else if !tab.painted, tab.problem == nil { Waiting(name: Address.name(tab.host)).transition(.opacity) }
                else if tab.shot == nil, tab.card == nil, tab.problem == nil, covered == tab.id { Picture(tab: tab, stage: stage, shot: nil) }
                if let p = tab.problem { Trouble(problem: p) { Feel.touch(); tab.reload() } signIn: { Feel.touch(); tab.go(URL(string: "http://\(Reach.apple)/")!) } }
            }
            Look.bg.opacity(browser.typing && !tab.atHome ? 1 : 0).animation(Motion.quick, value: browser.typing)
        }
        .frame(width: size.width, height: size.height)
        .onChange(of: tab.atHome) { if tab.atHome, !browser.isPrivate, !Motion.calm { Task { try? await Task.sleep(for: .milliseconds(230)); stage.galaxy.ring(0.9); Feel.touch(0.45) } } }
        // The picture stays for a moment while WebKit draws the page behind it.
        .onChange(of: tab.id) { _, id in covered = id; Task { try? await Task.sleep(for: .milliseconds(180)); if covered == id { covered = nil } } }
    }
}

/// A page comes out of what you pressed, and sinks back into the galaxy when you go home.
struct Bloom: ViewModifier, Animatable {
    var t: CGFloat
    let from: CGRect, size: CGSize
    var animatableData: CGFloat { get { t } set { t = newValue } }
    func body(content: Content) -> some View {
        let calm = Motion.calm || from == .zero, k = calm ? 1 : max(0, t), on = min(1, max(0, t / 0.2)), mix = { (a: CGFloat, b: CGFloat) in a + (b - a) * k }
        let r = CGRect(x: mix(from.minX, 0), y: mix(from.minY, 0), width: mix(from.width, size.width), height: mix(from.height, size.height)), scale = r.width / max(1, size.width)
        content.frame(width: size.width, height: size.height)
            .scaleEffect(scale, anchor: .topLeading).frame(width: max(1, r.width), height: max(1, r.height), alignment: .topLeading)
            .clipShape(.rect(cornerRadius: k > 0.999 ? 0 : mix(min(24, from.height / 2), 50), style: .continuous))
            .offset(x: r.minX, y: r.minY).frame(width: size.width, height: size.height, alignment: .topLeading)
            .opacity(calm ? t : on * on)
    }
}

/// A page that has nothing to show yet: its name, like on its card among the tabs. Not when it only takes a blink.
struct Waiting: View {
    let name: String
    @State private var here = false
    var body: some View {
        Look.bg.overlay { Text(name).inter(34, 590, Look.dim).lineLimit(1).minimumScaleFactor(0.5).padding(30).opacity(here ? 1 : 0) }
            .task { try? await Task.sleep(for: .milliseconds(220)); withAnimation(.easeOut(duration: 0.35)) { here = true } }
    }
}

/// The last picture of a page.
struct Shot: View {
    let image: UIImage, tab: Tab, safe: CGFloat
    var body: some View {
        VStack(spacing: 0) {
            (tab.painted ? tab.top : Look.bg).frame(height: safe)
            // As wide as the page was, also when the phone has been turned since.
            GeometryReader { g in Image(uiImage: image).resizable().frame(width: g.size.width, height: g.size.width * image.size.height / max(1, image.size.width)) }.clipped()
        }
        .background(tab.painted ? tab.top : Look.bg)
    }
}

/// A tab as a picture, as large as the screen.
struct Picture: View {
    let tab: Tab, stage: Stage
    /// Handed over, not looked up in here: a new picture that comes while the list of tabs is still being built would be missed.
    let shot: UIImage?
    /// How much of it you see, from the top. The name is in the middle of that.
    var room: CGFloat?
    init(tab: Tab, stage: Stage, shot: UIImage?, room: CGFloat? = nil) { self.tab = tab; self.stage = stage; self.room = room; self.shot = shot }
    var body: some View {
        if tab.atHome { HomePicture(stage: stage, isPrivate: tab.isPrivate) }
        else if let s = shot { Shot(image: s, tab: tab, safe: stage.safe.top) }
        else { Look.card.overlay { Text(Address.name(tab.host)).inter(34, 590, Look.dim).lineLimit(1).minimumScaleFactor(0.5).padding(30).offset(y: room.map { ($0 - stage.size.height) / 2 } ?? 0) } }
    }
}

/// The color above the page. A real view like the page itself, so both change at the same moment when another tab comes to the front.
private struct Strip: UIViewRepresentable {
    let color: Color
    func makeUIView(context: Context) -> UIView { let v = UIView(); v.isUserInteractionEnabled = false; v.backgroundColor = UIColor(color); return v }
    func updateUIView(_ v: UIView, context: Context) { let c = UIColor(color); if v.backgroundColor != c { context.animate { v.backgroundColor = c } } }
}

struct PageHost: UIViewRepresentable {
    let web: UIView?, below: CGFloat
    func makeUIView(context: Context) -> Holder { Holder() }
    func updateUIView(_ v: Holder, context: Context) { v.hold(web as? WebKit.WKWebView, below: below) }

    /// The page always fills this. While a page or a video is in full screen, WebKit has moved the page to a window
    /// of its own and left a stand-in here. Taking the page back then, or leaving its old size on it afterwards, is
    /// what made pages thin after turning the phone.
    final class Holder: UIView {
        private weak var web: WebKit.WKWebView?
        private var below: CGFloat = 0, full: NSKeyValueObservation?
        init() { super.init(frame: .zero); backgroundColor = UIColor(Look.bg); clipsToBounds = true }
        required init?(coder: NSCoder) { nil }

        func hold(_ web: WebKit.WKWebView?, below: CGFloat) {
            self.below = below
            if self.web !== web {
                self.web = web
                full = web?.observe(\.fullscreenState) { [weak self] _, _ in MainActor.assumeIsolated { self?.settle() } }
            }
            settle()
        }
        private func settle() {
            if let web, web.fullscreenState != .notInFullscreen { straighten(); return }
            for s in subviews where s !== web { s.removeFromSuperview() }
            guard let web else { return }
            if web.superview !== self { web.autoresizingMask = [.flexibleWidth, .flexibleHeight]; addSubview(web) }
            fit(web)
            // The page ends above the bar, but scrolls behind it.
            if web.scrollView.contentInset.bottom != below { web.scrollView.contentInset.bottom = below; web.scrollView.verticalScrollIndicatorInsets.bottom = below; web.obscuredContentInsets = UIEdgeInsets(top: 0, left: 0, bottom: below, right: 0) }
        }
        /// Not by its frame, because a page that glides back up has one of its own.
        private func fit(_ web: UIView) { let m = CGPoint(x: bounds.midX, y: bounds.midY); if web.bounds.size != bounds.size || web.center != m, bounds.width > 0 { web.bounds.size = bounds.size; web.center = m } }
        /// When the phone turns while full screen is still opening, WebKit's own view keeps the old size. It gets the window's.
        private func straighten() {
            Task { [weak self] in
                for wait in [0.5, 0.6] {
                    try? await Task.sleep(for: .seconds(wait))
                    guard let web = self?.web, web.fullscreenState == .inFullscreen, let window = web.window, window !== self?.window else { continue }
                    var v: UIView = web
                    while let up = v.superview, up !== window { v = up; if let over = v.superview, over.bounds.size == window.bounds.size, v.bounds.size == CGSize(width: over.bounds.height, height: over.bounds.width) { v.frame = over.bounds } }
                }
            }
        }
        override func layoutSubviews() {
            super.layoutSubviews(); guard let web else { return }
            if web.fullscreenState != .notInFullscreen { straighten() } else if web.superview === self { fit(web) }
        }
    }
}
import LinkPresentation
import WebKit

struct Trouble: View {
    let problem: Problem, again: () -> Void, signIn: () -> Void
    var body: some View {
        ZStack {
            Look.bg
            VStack(spacing: 12) {
                Text(problem.title).inter(30, 590).multilineTextAlignment(.center)
                Text(problem.text).inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
                if problem.looking || problem.found != nil {
                    ZStack(alignment: .top) {
                        if let f = problem.found { Text(f.words).inter(17, 400, Look.mid).transition(.opacity) } else { Text("Checking your connection").inter(17, 400, Look.dim).transition(.opacity) }
                    }.multilineTextAlignment(.center).lineSpacing(5).frame(minHeight: 52, alignment: .top).padding(.top, 8)
                }
                if problem.found == .signIn { Button("Open the sign-in page", action: signIn).buttonStyle(MainButton(small: true)).padding(.top, 18) }
                else if let n = problem.blocked { Button("Unblock @\(n)") {
                    #if HANDLES
                    Handles.shared.block(n, false)
                    #endif
                    again()
                }.buttonStyle(MainButton(small: true)).padding(.top, 18) }
                else { Button("Try again", action: again).buttonStyle(MainButton(small: true)).padding(.top, 18) }
            }.padding(.horizontal, 28).frame(maxWidth: Look.column).padding(.bottom, 60)
        }
    }
}

/// In front of everything private until it's you.
struct Locked: View {
    let browser: Browser, stage: Stage
    var body: some View {
        let can = Lock.possible
        ZStack {
            Look.bg.overlay { SkyPicture(stage: stage, isPrivate: true) }.clipped()
            VStack(spacing: 12) {
                Text("Private tabs are locked").inter(30, 590).multilineTextAlignment(.center).accessibilityAddTraits(.isHeader)
                Text(can ? "Only you can open them." : "Turn on a passcode in the iPhone’s settings to open them.").inter(17, 400, Look.dim).multilineTextAlignment(.center)
                if can { Button("Unlock with \(Lock.name)") { Task { await browser.lock.ask() } }.buttonStyle(MainButton()).disabled(browser.lock.asking).padding(.top, 24) }
                Button("Go to normal tabs") { Feel.touch(0.4); withAnimation(Motion.move) { browser.show(private: false) } }.buttonStyle(Quiet(44)).inter(17, 400, Look.dim)
            }.padding(28)
        }
        .contentShape(.rect)
        // iOS can only show Face ID while the app is in front.
        .task(id: stage.awake) { if stage.awake { try? await Task.sleep(for: .milliseconds(220)); if !Task.isCancelled { await browser.lock.ask(byItself: true) } } }
        .onDisappear { browser.opened() }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let url: URL, quiet: Bool
    func makeUIViewController(context: Context) -> UIActivityViewController { UIActivityViewController(activityItems: quiet ? [Quietly(url)] : [url], applicationActivities: nil) }
    func updateUIViewController(_ c: UIActivityViewController, context: Context) {}
}

/// iOS opens a link by itself to show a picture and a title in the share sheet. For a private tab it doesn't have to.
private final class Quietly: NSObject, UIActivityItemSource {
    let url: URL
    init(_ u: URL) { url = u }
    func activityViewControllerPlaceholderItem(_ c: UIActivityViewController) -> Any { url }
    func activityViewController(_ c: UIActivityViewController, itemForActivityType t: UIActivity.ActivityType?) -> Any? { url }
    func activityViewControllerLinkMetadata(_ c: UIActivityViewController) -> LPLinkMetadata? { let m = LPLinkMetadata(); m.originalURL = url; m.url = url; m.title = Address.host(url); return m }
}
