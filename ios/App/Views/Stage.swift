import SwiftUI
import StoreKit
import UIKit.UIGestureRecognizerSubclass

/// How the page, the tab overview and the tabs beside this one move.
@Observable final class Stage {
    /// 0 is the page, 1 is its small picture in the overview.
    var t: CGFloat = 0
    var pull = CGSize.zero
    var slide: CGFloat = 0
    /// How far your finger has lifted the bar.
    private(set) var raised: CGFloat = 0
    /// The bar holds what belongs to all tabs: private, a new one, done.
    private(set) var shelf = false
    /// You are at all tabs, not only on your way there.
    private(set) var there = false
    var overview = false { didSet { if !overview { stands = false; waits = false } } }
    var settled = false
    /// All tabs are built, so they can move. And: they should come as soon as they are.
    @ObservationIgnored private var stands = false
    @ObservationIgnored private var waits = false
    /// Where on the screen the page gets small. Set once for every way in and out: a list that moves along with its own scrolling never comes to rest.
    @ObservationIgnored private(set) var aim = UnitPoint.center
    private func point(_ i: Int) { let r = rect(i); aim = size.width > 0 && size.height > 0 ? UnitPoint(x: r.midX / size.width, y: min(1, max(0, r.midY / size.height))) : .center }
    var scroll: CGFloat = 0
    var position = ScrollPosition(y: 0)
    /// Which step of the introduction, or nil when it is over. -1 while the dots gather.
    var intro: Int?
    /// The logo has opened, and everything may come in.
    var opened = false
    /// The bar is there, also when you can't see it yet.
    var barred = false
    /// A message by the island needs the room of the clock.
    var wide = false
    /// Where the bar's field is, and whether it has become a panel.
    var plate = CGRect.zero
    var drawn = false
    /// A menu or a tab is being pulled. What lies under the finger moves along, so letting go must not press it.
    @ObservationIgnored private(set) var pulling = false
    func pulls(_ on: Bool) { if on { pulling = true } else { Task { try? await Task.sleep(for: .milliseconds(120)); pulling = false } } }
    /// How far the bar has become a panel, from 0 to 1.
    var pour: CGFloat = 0
    /// What you pressed to open a page. The page grows out of it. Nil: out of the bar.
    @ObservationIgnored var origin: CGRect?
    /// The app is in front, and you can use it.
    var awake = false
    let galaxy = Galaxy(), sparks = Sparks()
    #if HANDLES
    /// You are done with the screen for a name. In the first start it was the last step.
    @ObservationIgnored var ending: (() -> Void)?
    func named(_ yes: Bool, _ b: Browser) { withAnimation(Motion.move) { b.naming = nil }; if yes { ending?() } }
    #endif
    var seats: Seats { Seats(size: size, top: safe.top, bottom: safe.bottom, lift: higher) }
    /// How much higher everything on the home screen starts, because there is a lot of it.
    var higher: CGFloat = 0
    /// The introduction just ended: the home screen lets the ball grow first, then comes in.
    var arriving = false
    var size = CGSize(width: 402, height: 874)
    var safe = EdgeInsets()
    /// What happens as soon as the first picture is on the screen.
    @ObservationIgnored var first: (() -> Void)?
    /// Takes away the logo that iOS showed while the app started.
    @ObservationIgnored var lift: ((_ slowly: Bool) -> Void)?
    /// What you search for among the tabs.
    var search = ""
    /// Which place the tab flies from, when the tabs shown are not all of them.
    private(set) var from: Int?
    /// The tab under your finger while you move it, and the group it is held over.
    var carried: UUID?
    var over: String?
    /// You are giving a group its name.
    var naming: Naming?
    struct Naming { var group: TabGroup?; var tab: Tab? }
    @ObservationIgnored weak var browser: Browser?
    @ObservationIgnored private var way: Axis?
    @ObservationIgnored private var ready = false
    /// The tab you swiped to, while the page still moves there.
    @ObservationIgnored private var landing: (id: Int, then: () -> Void)?
    @ObservationIgnored private var landings = 0

    // MARK: Opening

    /// The logo tips over, spins, and pours out into the galaxy. The first time it does that slowly, and there is no light in it yet.
    func enter() {
        guard !opened else { return }
        if intro != nil { galaxy.build = Build(); if Motion.calm { galaxy.goal = seats.hello } else { galaxy.pour(from: seats.logo(seats.hello), to: seats.hello, slow: true) }; opened = true } else {
            if Motion.calm { galaxy.goal = seats.home } else { galaxy.pour(from: seats.logo(seats.home), to: seats.home, slow: false); Feel.pour() }
            Task { try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 480)); withAnimation(Motion.slow) { opened = true }; try? await Task.sleep(for: .seconds(1.6)); galaxy.speed = 3.2; tellNews() }
        }
        lift?(false)
    }

    /// A link brought you here before the setup was over. The page goes first, and the setup comes the next time.
    func postpone() {
        guard intro != nil else { return }
        galaxy.route = nil; galaxy.build = nil; galaxy.goal = seats.home; sparks.light = 0; sparks.clear(); barred = true; withAnimation(Motion.quick) { intro = nil }
    }
    /// Once after an update, when you are just looking at the home screen.
    private func tellNews() {
        guard let b = browser, b.prefs.introduced, b.prefs.news < NewsPanel.now, b.current.atHome, !b.current.leaving, !b.isPrivate, !b.typing, b.panel == nil, !overview, !b.speeding, !b.probing, awake else { return }
        b.prefs.news = NewsPanel.now; b.panel = .news
    }

    /// The question if you would rate Aphelion, Apple's own and nothing before it. Only while you rest on the home screen, with nothing open and nothing on its way.
    func rest() {
        resting?.cancel(); resting = Task {
            try? await Task.sleep(for: .seconds(8))
            guard !Task.isCancelled, let b = browser, b.prefs.mayAsk(Self.version), calm(b), let s = UIApplication.shared.connectedScenes.first(where: { $0.activationState == .foregroundActive }) as? UIWindowScene else { return }
            b.prefs.rated = Self.version; AppStore.requestReview(in: s)
        }
    }
    @ObservationIgnored private var resting: Task<Void, Never>?
    static let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
    private func calm(_ b: Browser) -> Bool { opened && intro == nil && b.current.atHome && !b.current.leaving && !b.isPrivate && !b.typing && b.panel == nil && b.sharing == nil && b.note == nil && !overview && !b.speeding && !b.probing && awake && b.prefs.news >= NewsPanel.now }

    // MARK: The overview

    var columns: Int { max(2, Int((size.width - 26) / 210)) }
    /// Clear of the camera when the phone lies on its side.
    var side: CGFloat { max(20, safe.leading, safe.trailing) }
    var cell: CGSize { let n = CGFloat(columns), w = (size.width - 2 * side - 14 * (n - 1)) / n; return CGSize(width: w, height: w * min(1.41, size.height / max(1, size.width))) }
    static let label: CGFloat = 38, gap: CGFloat = 16
    var row: CGFloat { cell.height + Self.label + Self.gap }
    /// The search field, and under it the names of your groups.
    static let field: CGFloat = 46, names: CGFloat = 40
    var named: Bool { browser.map { !$0.isPrivate && !$0.groups.isEmpty } ?? false }
    var head: CGFloat { Self.field + 18 + (named ? Self.names + 8 : 0) }
    var above: CGFloat { max(safe.top, 20) + 6 + head }
    /// The tabs in the overview: those you move between, or everything that fits what you search for.
    func shown(_ b: Browser) -> [Tab] { b.find(search) ?? b.list }
    func rect(_ i: Int) -> CGRect { CGRect(x: side + CGFloat(i % columns) * (cell.width + 14), y: above + CGFloat(i / columns) * row - scroll, width: cell.width, height: cell.height) }

    func prepare(_ b: Browser) {
        guard !overview else { return }
        // Only as far as it takes to have the current one, with its name, free of the bar.
        let y = above + CGFloat(b.place / columns) * row, room = size.height - safe.bottom - 62, end = max(0, y + row - Self.gap - room)
        scroll = end; position = ScrollPosition(y: end); settled = false; overview = true; point(b.place)
        Task { await b.current.picture() }
    }
    func open(_ b: Browser) {
        land(); prepare(b); Feel.touch(); there = true
        if stands { rise() } else { waits = true; Task { try? await Task.sleep(for: .milliseconds(80)); come() } }
    }
    /// What is built and moved in the same moment doesn't move: it stands still and is suddenly there at the end. So first the one, then the other.
    func built() { DispatchQueue.main.async { [self] in if overview { stands = true; come() } } }
    private func come() { if waits { waits = false; rise() } }
    private func rise() { withAnimation(Motion.move) { t = 1; raised = 0; shelf = true } completion: { [self] in if t == 1 { settled = true; pull = .zero } } }
    /// Straight back to the page, without moving.
    func reset() { t = 0; pull = .zero; slide = 0; raised = 0; shelf = false; there = false; landing = nil; overview = false; settled = false; search = ""; from = nil; naming = nil }
    func close(_ b: Browser, to tab: Tab? = nil) {
        settled = false; pull = .zero; there = false; waits = false
        let goal = tab ?? b.current; from = b.find(search)?.firstIndex { $0 === goal }
        if let tab { b.select(tab) }
        point(from ?? b.place); b.follow()
        Feel.touch(0.4)
        withAnimation(Motion.move) { t = 0; raised = 0; shelf = false } completion: { [self] in if t == 0, !there { overview = false; search = ""; from = nil } }
    }

    // MARK: Your finger on the bar

    /// Everything follows the finger exactly, and keeps its speed when you let go.
    func drag(_ d: CGSize, _ b: Browser) { var fast = Transaction(); fast.tracksVelocity = true; withTransaction(fast) { move(d, b) } }
    private func move(_ d: CGSize, _ b: Browser) {
        if way == nil {
            land(); ready = false
            way = abs(d.width) > abs(d.height) ? .horizontal : .vertical
            if way == .vertical, d.height < 0 { prepare(b) }
        }
        if way == .horizontal {
            let x = d.width, open = x > 0 ? b.place > 0 : b.place < b.list.count - 1 || !b.current.atHome
            slide = open ? x : x / 3.4
            // From here on it goes to the next tab when you let go.
            let far = open && abs(x) > size.width * 0.35; if far != ready { ready = far; if far { Feel.step() } }
        } else if overview {
            let up = max(0, -d.height)
            // The page is already on its way to its place, and the other tabs come closer while you pull.
            pull = d; raised = up * 0.62; if !Motion.calm { t = min(0.5, up / size.height * 0.85) }
            let far = up > size.height * 0.13
            if far != ready { ready = far; Feel.step(); withAnimation(Motion.move) { shelf = far } }
        }
    }
    /// The tab you swiped to is there. Also when you swipe on before the page stands still.
    private func land() { guard let l = landing else { return }; landing = nil; l.then() }
    /// Where it would come to rest, when you let go with some speed.
    func drop(_ d: CGSize, _ rest: CGSize, _ b: Browser) {
        defer { way = nil; ready = false }
        if way == .horizontal {
            let x = d.width, go = x + (rest.width - x) * 0.5, next = go < 0 ? b.place + 1 : b.place - 1
            let can = go > 0 ? next >= 0 : next < b.list.count || !b.current.atHome
            guard abs(go) > size.width * 0.35, can else { withAnimation(Motion.move) { slide = 0 }; return }
            Feel.touch(); landings += 1; let id = landings
            landing = (id, { [self] in if next >= b.list.count { b.newTab(private: b.isPrivate) } else { b.select(b.list[next]) }; slide = 0 })
            // Short: you can only scroll the new page once it stands still.
            withAnimation(.smooth(duration: 0.3)) { slide = (go < 0 ? -1 : 1) * (size.width + 14) } completion: { [self] in if landing?.id == id { land() } }
        } else if overview {
            if d.height < -size.height * 0.13 || rest.height < -150 { open(b) } else { withAnimation(Motion.move) { pull = .zero; t = 0; raised = 0; shelf = false } completion: { [self] in if t == 0, way == nil, !there { overview = false } } }
        }
    }
}

/// Your finger on the bar. Unlike a SwiftUI drag it also works when your thumb rested on the bar before,
/// because the menu you get by holding can't take it away. Held longer than that, the menu is there and gets the finger.
struct Stroke: UIGestureRecognizerRepresentable {
    let on: Bool, moved: (CGSize) -> Void, done: (CGSize, CGSize) -> Void
    init(on: Bool, moved: @escaping (CGSize) -> Void, done: @escaping (CGSize, CGSize) -> Void) { self.on = on; self.moved = moved; self.done = done }
    func makeUIGestureRecognizer(context: Context) -> Thumb { let g = Thumb(); g.maximumNumberOfTouches = 1; return g }
    func updateUIGestureRecognizer(_ g: Thumb, context: Context) { if g.isEnabled != on { g.isEnabled = on } }
    func handleUIGestureRecognizerAction(_ g: Thumb, context: Context) {
        let w = g.view?.window ?? g.view, d = g.translation(in: w), v = g.velocity(in: w), size = CGSize(width: d.x, height: d.y)
        switch g.state {
        // It starts from zero, so nothing jumps.
        case .began: let p = g.location(in: nil), x = p.x - g.start.x, y = p.y - g.start.y, far = max(1, hypot(x, y)); moved(CGSize(width: x / far * 0.1, height: y / far * 0.1)); g.setTranslation(.zero, in: w)
        case .changed: moved(size)
        case .ended: done(size, CGSize(width: d.x + v.x / 4, height: d.y + v.y / 4))
        case .cancelled: done(.zero, .zero)
        default: break
        }
    }
    final class Thumb: UIPanGestureRecognizer {
        private(set) var start = CGPoint.zero
        private var since = 0.0, going = false
        override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent) { since = e.timestamp; start = t.first?.location(in: nil) ?? .zero; going = false; super.touchesBegan(t, with: e) }
        override func touchesMoved(_ t: Set<UITouch>, with e: UIEvent) {
            if state == .possible, !going, let p = t.first?.location(in: nil) {
                if e.timestamp - since > 0.55 { state = .failed; return }
                going = hypot(p.x - start.x, p.y - start.y) > 4
            }
            super.touchesMoved(t, with: e)
        }
        override func canBePrevented(by g: UIGestureRecognizer) -> Bool { false }
    }
}

/// Takes the page from the whole screen to its place in the overview, and lets your finger pull on it on the way.
/// With Reduce Motion it fades instead of flying there.
struct Shrink: ViewModifier, Animatable {
    var t: CGFloat, x: CGFloat, y: CGFloat
    let size: CGSize, to: CGRect
    var animatableData: AnimatablePair<CGFloat, AnimatablePair<CGFloat, CGFloat>> { get { .init(t, .init(x, y)) } set { t = newValue.first; x = newValue.second.first; y = newValue.second.second } }
    func body(content: Content) -> some View {
        let calm = Motion.calm, t = calm ? 0 : self.t, up = max(0, -y), k = 1 - min(0.55, up / size.height * 0.95), w = size.width * k, h = size.height * k
        let from = CGRect(x: (size.width - w) / 2 + x * 0.7, y: (size.height - h) * 0.42 - up * 0.12, width: w, height: h)
        let mix = { (a: CGFloat, b: CGFloat) in a + (b - a) * t }
        let r = CGRect(x: mix(from.minX, to.minX), y: mix(from.minY, to.minY), width: mix(from.width, to.width), height: mix(from.height, to.height))
        let moving = t > 0.001 || up > 0.5
        content.frame(width: size.width, height: size.height)
            .scaleEffect(r.width / size.width, anchor: .topLeading)
            .frame(width: r.width, height: r.height, alignment: .topLeading)
            .clipShape(.rect(cornerRadius: moving ? mix(48 * k, 22) : 0, style: .continuous))
            .offset(x: r.minX, y: r.minY)
            .frame(width: size.width, height: size.height, alignment: .topLeading)
            .opacity(calm ? 1 - self.t : 1)
    }
}
