import SwiftUI

/// How the page, the tab overview and the tabs beside this one move.
@Observable final class Stage {
    /// 0 is the page, 1 is its small picture in the overview.
    var t: CGFloat = 0
    var pull = CGSize.zero
    var slide: CGFloat = 0
    var overview = false
    var settled = false
    var scroll: CGFloat = 0
    var position = ScrollPosition(y: 0)
    /// Which step of the introduction, or nil when it is over. -1 while the dots gather.
    var intro: Int?
    /// The logo has opened, and everything may come in.
    var opened = false
    /// The bar is there, also when you can't see it yet.
    var barred = false
    /// The app is in front, and you can use it.
    var awake = false
    let galaxy = Galaxy(), sparks = Sparks()
    var seats: Seats { Seats(size: size, top: safe.top, bottom: safe.bottom) }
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
    private var way: Axis?
    private var ready = false

    // MARK: Opening

    /// The logo tips over, spins, and pours out into the galaxy. The first time it does that slowly, and there is no light in it yet.
    func enter() {
        guard !opened else { return }
        if intro != nil { galaxy.build = Build(); if Motion.calm { galaxy.goal = seats.hello } else { galaxy.pour(from: seats.logo(seats.hello), to: seats.hello, slow: true) }; opened = true } else {
            if Motion.calm { galaxy.goal = seats.home } else { galaxy.pour(from: seats.logo(seats.home), to: seats.home, slow: false); Feel.pour() }
            Task { try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 480)); withAnimation(Motion.slow) { opened = true }; try? await Task.sleep(for: .seconds(1.6)); galaxy.speed = 3.2 }
        }
        lift?(false)
    }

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
        let y = above + CGFloat(b.place / columns) * row, room = size.height - safe.bottom - 110, end = max(0, y + row - room)
        scroll = end; position = ScrollPosition(y: end); settled = false; overview = true
        Task { await b.current.picture() }
    }
    func open(_ b: Browser) {
        prepare(b); Feel.touch()
        withAnimation(Motion.move) { t = 1 } completion: { [self] in if t == 1 { settled = true; pull = .zero } }
    }
    /// Straight back to the page, without moving.
    func reset() { t = 0; pull = .zero; slide = 0; overview = false; settled = false; search = ""; from = nil; naming = nil }
    func close(_ b: Browser, to tab: Tab? = nil) {
        settled = false; pull = .zero
        let goal = tab ?? b.current; from = b.find(search)?.firstIndex { $0 === goal }
        if let tab { b.select(tab) }
        b.follow()
        Feel.touch(0.4)
        withAnimation(Motion.move) { t = 0 } completion: { [self] in if t == 0 { overview = false; search = ""; from = nil } }
    }

    // MARK: Your finger on the bar

    func drag(_ v: DragGesture.Value, _ b: Browser) {
        if way == nil {
            way = abs(v.translation.width) > abs(v.translation.height) ? .horizontal : .vertical
            if way == .vertical, v.translation.height < 0 { prepare(b) }
        }
        if way == .horizontal {
            let x = v.translation.width, open = x > 0 ? b.place > 0 : b.place < b.list.count - 1 || !b.current.atHome
            slide = open ? x : x / 3.4
        } else if overview {
            pull = v.translation
            let far = v.translation.height < -size.height * 0.13
            if far != ready { ready = far; Feel.step() }
        }
    }
    func drop(_ v: DragGesture.Value, _ b: Browser) {
        defer { way = nil; ready = false }
        if way == .horizontal {
            let x = v.translation.width, go = x + (v.predictedEndTranslation.width - x) * 0.5, next = go < 0 ? b.place + 1 : b.place - 1
            let can = go > 0 ? next >= 0 : next < b.list.count || !b.current.atHome
            guard abs(go) > size.width * 0.35, can else { withAnimation(Motion.move) { slide = 0 }; return }
            Feel.touch()
            withAnimation(Motion.move) { slide = (go < 0 ? -1 : 1) * (size.width + 14) } completion: { [self] in
                if next >= b.list.count { b.newTab(private: b.isPrivate) } else { b.select(b.list[next]) }
                slide = 0
            }
        } else if overview {
            if v.translation.height < -size.height * 0.13 || v.predictedEndTranslation.height < -150 { open(b) } else { withAnimation(Motion.move) { pull = .zero } completion: { [self] in if t == 0 { overview = false } } }
        }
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
