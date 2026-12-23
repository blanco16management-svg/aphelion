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
        // Built before it shows, so nothing stands still when it comes in.
        .overlay { if stage.barred, !locked {
            let on = stage.intro == nil && stage.opened
            over.opacity(stage.overview ? 0 : 1).animation(Motion.quick, value: stage.overview)
                .opacity(on ? 1 : 0).offset(y: on || Motion.calm ? 0 : 36).animation(.smooth(duration: 0.6).delay(stage.arriving ? 0.5 : 0), value: on)
                .allowsHitTesting(on && !stage.overview).accessibilityHidden(!on || stage.overview)
        } }
        .overlay { if stage.barred { Halo(browser: browser, stage: stage) } }
        .overlay { if stage.intro != nil { Intro(browser: browser, stage: stage).transition(.opacity) } }
        .onAppear { stage.first = { stage.enter() } }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .sheet(item: $browser.panel) { p in
            Group { switch p { case .menu: MenuPanel(browser: browser, stage: stage); case .history: HistoryPanel(browser: browser); case .downloads: DownloadsPanel(); case .settings: SettingsPanel(browser: browser) } }
                .presentationBackground(Look.card).preferredColorScheme(.dark).dynamicTypeSize(...DynamicTypeSize.accessibility1)
        }
        .sheet(item: $browser.sharing) { ShareSheet(url: $0.url).presentationDetents([.medium, .large]) }
        .alert("Open another app?", isPresented: Binding { browser.leaving != nil } set: { if !$0 { browser.leaving = nil } }, presenting: browser.leaving) { u in
            Button("Open") { UIApplication.shared.open(u) }
            Button("Cancel", role: .cancel) {}
        } message: { u in Text("This link leaves Aphelion.\n\(u.scheme ?? "")") }
    }

    private var locked: Bool { browser.isPrivate && browser.sealed }

    /// The page you are on, and the ones beside it while you swipe.
    private func sheet(_ size: CGSize) -> some View {
        ZStack {
            Face(browser: browser, stage: stage, tab: browser.current, size: size).overlay { Color.white.opacity(browser.current.atHome ? Card.lift * stage.t : 0).allowsHitTesting(false) }.offset(x: stage.slide)
            if stage.slide != 0 {
                let next = browser.place + (stage.slide < 0 ? 1 : -1), l = browser.list
                if l.indices.contains(next) { Picture(tab: l[next], stage: stage).frame(width: size.width, height: size.height).clipped().offset(x: stage.slide + (stage.slide < 0 ? 1 : -1) * (size.width + 14)) }
                else if next >= l.count, !browser.current.atHome { HomePicture(stage: stage, isPrivate: browser.isPrivate).offset(x: stage.slide + size.width + 14) }
            }
        }
        .modifier(Shrink(t: stage.t, x: stage.pull.width, y: stage.pull.height, size: size, to: stage.rect(stage.from ?? browser.place)))
        .opacity(stage.settled ? 0 : 1).allowsHitTesting(!stage.overview)
    }

    /// The bar, and what you see while you type.
    private var over: some View {
        ZStack(alignment: .bottom) {
            if browser.typing { Color.clear.contentShape(.rect).onTapGesture { withAnimation(Motion.move) { browser.typing = false } } }
            VStack(spacing: 12) {
                if let n = browser.note { Text(n).inter(15, 510, Look.mid).padding(.horizontal, 18).frame(height: 38).background(Look.card2, in: .capsule).transition(.opacity.combined(with: .offset(y: 8))) }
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
    var body: some View {
        ZStack {
            Home(browser: browser, stage: stage, tab: tab, size: size)
                .opacity(tab.atHome ? 1 : 0).allowsHitTesting(tab.atHome)
            // Already there while you wait on the home screen, so the page can get ready behind it.
            if !tab.atHome || tab.leaving {
                VStack(spacing: 0) {
                    tab.top.frame(height: stage.safe.top)
                    PageHost(web: tab.web, below: stage.safe.bottom + 72).padding(.leading, stage.safe.leading).padding(.trailing, stage.safe.trailing)
                }
                .background(tab.top)
                .opacity(tab.painted && !tab.atHome ? 1 : 0).allowsHitTesting(!tab.atHome).accessibilityHidden(tab.atHome)
            }
            if !tab.atHome {
                if let s = tab.shot, tab.problem == nil, !tab.painted || covered == tab.id { Shot(image: s, tab: tab, safe: stage.safe.top) }
                else if !tab.painted, tab.problem == nil { Waiting(name: Address.name(tab.host)).transition(.opacity) }
                if let p = tab.problem { Trouble(problem: p) { Feel.touch(); tab.reload() } }
            }
            Look.bg.opacity(browser.typing && !tab.atHome ? 1 : 0).animation(Motion.quick, value: browser.typing)
        }
        .frame(width: size.width, height: size.height)
        // The picture stays for a moment while WebKit draws the page behind it.
        .onChange(of: tab.id) { _, id in covered = id; Task { try? await Task.sleep(for: .milliseconds(180)); if covered == id { covered = nil } } }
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
    var body: some View {
        if tab.atHome { HomePicture(stage: stage, isPrivate: tab.isPrivate) }
        else if let s = tab.shot { Shot(image: s, tab: tab, safe: stage.safe.top) }
        else { Look.card.overlay { Text(Address.name(tab.host)).inter(34, 590, Look.dim).lineLimit(1).minimumScaleFactor(0.5).padding(30) } }
    }
}

struct PageHost: UIViewRepresentable {
    let web: UIView?, below: CGFloat
    func makeUIView(context: Context) -> UIView { let v = UIView(); v.backgroundColor = UIColor(Look.bg); v.clipsToBounds = true; return v }
    func updateUIView(_ v: UIView, context: Context) {
        for s in v.subviews where s !== web { s.removeFromSuperview() }
        guard let web = web as? WebKit.WKWebView else { return }
        if web.superview !== v { web.frame = v.bounds; web.autoresizingMask = [.flexibleWidth, .flexibleHeight]; v.addSubview(web) }
        // The page ends above the bar, but scrolls behind it.
        if web.scrollView.contentInset.bottom != below { web.scrollView.contentInset.bottom = below; web.scrollView.verticalScrollIndicatorInsets.bottom = below; web.obscuredContentInsets = UIEdgeInsets(top: 0, left: 0, bottom: below, right: 0) }
    }
}
import WebKit

struct Trouble: View {
    let problem: Problem, again: () -> Void
    var body: some View {
        ZStack {
            Look.bg
            VStack(spacing: 12) {
                Text(problem.title).inter(30, 590).multilineTextAlignment(.center)
                Text(problem.text).inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
                Button("Try again", action: again).buttonStyle(MainButton(small: true)).padding(.top, 18)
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
                Button("Go to normal tabs") { Feel.touch(0.4); withAnimation(Motion.move) { browser.show(private: false) } }.buttonStyle(Quiet()).inter(17, 400, Look.dim).frame(minHeight: 44)
            }.padding(28)
        }
        .contentShape(.rect)
        // iOS can only show Face ID while the app is in front.
        .task(id: stage.awake) { if stage.awake { try? await Task.sleep(for: .milliseconds(220)); if !Task.isCancelled { await browser.lock.ask(byItself: true) } } }
        .onDisappear { browser.opened() }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let url: URL
    func makeUIViewController(context: Context) -> UIActivityViewController { UIActivityViewController(activityItems: [url], applicationActivities: nil) }
    func updateUIViewController(_ c: UIActivityViewController, context: Context) {}
}
