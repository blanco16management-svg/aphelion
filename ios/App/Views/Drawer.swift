import SwiftUI

/// Where the menu, settings and the other panels live. The bar swells up into one, one melts into the next, and pulled down it
/// flows back into the bar, exactly as far as your finger goes.
struct Drawer: View {
    @Bindable var browser: Browser
    let stage: Stage
    /// What is in it, also while it closes.
    @State private var kept: Panel?
    /// 0 is the bar, 1 is the whole panel.
    private var t: CGFloat { get { stage.pour } nonmutating set { stage.pour = newValue } }
    @State private var high: CGFloat = 420
    @State private var ready = false

    private var tall: Bool { high > stage.size.height - max(stage.safe.top, 10) - 11 }

    static let open = Animation.spring(duration: 0.46, bounce: 0.13), close = Animation.smooth(duration: 0.36)

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let p = kept {
                let to = place(p)
                Color.black.opacity(0.52 * min(1, max(0, t))).contentShape(.rect).onTapGesture { shut() }.gesture(pull(to, nil)).accessibilityHidden(true)
                ZStack(alignment: .top) { inside(p).frame(width: to.width, height: to.height, alignment: .top).id(p).transition(.opacity) }
                    .gesture(pull(to, p == .menu && !tall ? nil : to.minY + 84))
                    .modifier(Melt(t: t, from: stage.plate, to: to))
                    .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal).accessibilityAction(.escape) { shut() }
                    .environment(\.shut) { shut() }.environment(\.follow) { follow($0, to) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading).ignoresSafeArea()
        // While it closes, touches already go to what is behind it.
        .allowsHitTesting(browser.panel != nil).onChange(of: browser.panel, initial: true) { _, p in react(p) }
    }

    private func react(_ p: Panel?) {
        guard let p else {
            guard kept != nil else { return }
            withAnimation(Motion.calm ? Motion.quick : Self.close) { t = 0 } completion: { if browser.panel == nil { kept = nil; stage.drawn = false } }
            return
        }
        if kept == nil {
            kept = p; t = 0; stage.drawn = true
            Task { withAnimation(Motion.calm ? Motion.quick : Self.open) { t = 1 } }
        } else { withAnimation(Motion.calm ? Motion.quick : Self.open) { kept = p; t = 1 } }
    }
    private func shut() { Feel.touch(0.35); browser.panel = nil }

    /// The menu is as high as what is in it. The others take the whole screen, with a little of what lies behind around them.
    private func place(_ p: Panel) -> CGRect {
        let s = stage.size, edge: CGFloat = 8, two = p == .menu && MenuPanel.two(browser, s), w = min(s.width - 2 * max(edge, stage.safe.leading, stage.safe.trailing), two ? 780 : Look.column), top = max(stage.safe.top, 10) + 4, room = s.height - top - edge, h = p == .menu ? min(high, room) : room
        return CGRect(x: (s.width - w) / 2, y: s.height - edge - h, width: w, height: h)
    }
    @ViewBuilder private func inside(_ p: Panel) -> some View {
        switch p {
        case .menu:
            let menu = MenuPanel(browser: browser, stage: stage).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { high = $0 }
            // Only with very large text there is more than fits.
            if tall { ScrollView { menu }.scrollIndicators(.hidden).modifier(Pulls()) } else { menu }
        case .history: HistoryPanel(browser: browser)
        case .downloads: DownloadsPanel()
        case .settings: SettingsPanel(browser: browser)
        case .look: LookPanel(browser: browser)
        case .news: NewsPanel(browser: browser)
        case .report: ReportPanel(browser: browser)
        case .handle:
            #if HANDLES
            HandlePanel(browser: browser)
            #else
            EmptyView()
            #endif
        }
    }
    /// The upper edge stays under your finger.
    private func pull(_ to: CGRect, _ above: CGFloat?) -> Pan {
        Pan(.vertical, above: above) { d in
            stage.pulls(true); follow(d, to)
            let far = d > min(130, way(to) * 0.36); if far != ready { ready = far; Feel.step() }
        } done: { d, v in
            stage.pulls(false)
            let go = ready && v > -200 || d > 0 && v > 700; ready = false
            if go { browser.panel = nil; Feel.touch(0.5) } else { withAnimation(Self.open) { t = 1 } }
        }
    }
    private func way(_ to: CGRect) -> CGFloat { max(120, stage.plate.minY - to.minY) }
    private func follow(_ d: CGFloat, _ to: CGRect) {
        guard browser.panel != nil else { return }
        t = Motion.calm ? 1 : d > 0 ? max(0, 1 - d / way(to)) : 1 + min(0.05, -d / way(to) * 0.16)
    }
}

/// From the bar to the panel: first it gets wide, then it rises, like something that swells up. What is in it is always in its final place.
private struct Melt: ViewModifier, Animatable {
    var t: CGFloat, from: CGRect, to: CGRect
    var animatableData: AnimatablePair<CGFloat, CGRect.AnimatableData> { get { .init(t, to.animatableData) } set { t = newValue.first; to.animatableData = newValue.second } }
    func body(content: Content) -> some View {
        let calm = Motion.calm, k = calm ? 1 : t, a = from == .zero ? CGRect(x: to.minX + 12, y: to.maxY - 90, width: to.width - 24, height: 52) : from
        let soft = { (x: CGFloat) -> CGFloat in let x = min(1, max(0, x)); return x * x * (3 - 2 * x) }, mix = { (a: CGFloat, b: CGFloat, t: CGFloat) in a + (b - a) * t }
        let side = k > 1 ? k : soft(k * 1.9), left = mix(a.minX, to.minX, min(1, side)), right = mix(a.maxX, to.maxX, min(1, side)), top = mix(a.minY, to.minY, k), bottom = mix(a.maxY, to.maxY, soft(k * 1.6))
        let r = CGRect(x: left, y: top, width: max(1, right - left), height: max(1, bottom - top)), corner = min(r.height / 2, mix(a.height / 2, 46, soft(k * 2))), here = soft((t - 0.30) / 0.55)
        content.opacity(here)
            .frame(width: r.width, height: r.height, alignment: .top).clipShape(.rect(cornerRadius: corner, style: .continuous))
            .background { RoundedRectangle(cornerRadius: corner, style: .continuous).fill(Look.card) }
            .opacity(calm ? t : min(1, max(0, t / 0.09))).offset(x: r.minX, y: r.minY)
    }
}

/// The bar under the drawer: gone while there is a panel, back just before the panel has flowed into it.
struct Under<Content: View>: View {
    let stage: Stage
    @ViewBuilder let content: Content
    var body: some View { content.modifier(Gone(t: stage.pour)) }
}
private struct Gone: ViewModifier, Animatable {
    var t: CGFloat
    var animatableData: CGFloat { get { t } set { t = newValue } }
    func body(content: Content) -> some View { content.opacity(1 - min(1, max(0, t / 0.22))) }
}

extension EnvironmentValues {
    /// Closes the panel this is in. Nil in a sheet, which has its own way out.
    @Entry var shut: (() -> Void)?
    /// Takes the panel along while a list is pulled down past its top.
    @Entry var follow: ((CGFloat) -> Void)?
}
/// At the top and pulled down further: the panel comes along, and closes when it was far enough.
struct Pulls: ViewModifier {
    @Environment(\.shut) private var shut
    @Environment(\.follow) private var follow
    @State private var far = false
    func body(content: Content) -> some View {
        content.onScrollGeometryChange(for: CGFloat.self) { max(0, -$0.contentOffset.y - $0.contentInsets.top) } action: { a, y in if a != y { follow?(y); if y == 0 || (y > 76) != far, y > 0 || far { let now = y > 76; if now, !far { Feel.step() }; far = now } } }
            .onScrollPhaseChange { old, _, c in if old == .interacting, -c.geometry.contentOffset.y - c.geometry.contentInsets.top > 76 { shut?() } }
    }
}

/// After an update, once: what is new, and a way to it.
struct NewsPanel: View {
    let browser: Browser
    /// Raise this when there is something new to tell.
    static let now = 3
    @Environment(\.shut) private var shut
    var body: some View {
        VStack(spacing: 0) {
            Head("What’s new")
            ScrollView {
                VStack(spacing: 26) {
                    #if HANDLES
                    VStack(spacing: 14) {
                        one("A name of your own", "An @handle, if you want one.")
                        if Handles.shared.me == nil { Button("Choose a name") { browser.panel = nil; withAnimation(Motion.move) { browser.naming = .choose } }.buttonStyle(MainButton(small: true)) }
                    }
                    #endif
                    one("Privacy report", "How much was stopped, week by week.\nIt’s in the menu.")
                    one("Open in Aphelion", "Send a page here from other apps, with Share.")
                    one("Tabs remember", "The way back and your place on the page,\nalso after iOS has closed Aphelion.")
                }.padding(.top, 16).padding(.horizontal, 26).padding(.bottom, 20).frame(maxWidth: .infinity)
            }.scrollIndicators(.hidden).modifier(Pulls())
            Button("Continue") { shut?() }.buttonStyle(MainButton(wide: true)).padding(.horizontal, 26).padding(.bottom, 26)
        }
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(spacing: 4) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).lineSpacing(4) }.multilineTextAlignment(.center).accessibilityElement(children: .combine) }
}
