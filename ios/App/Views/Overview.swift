import SwiftUI
import UniformTypeIdentifiers

/// All tabs as small pictures. Swipe one to the left to close it, hold it for more, or hold and pull it somewhere else.
struct Overview: View {
    @Bindable var browser: Browser
    @Bindable var stage: Stage
    @FocusState private var typing: Bool
    @Namespace private var spot
    @State private var name = ""
    var body: some View {
        let c = stage.cell, list = stage.shown(browser)
        ZStack(alignment: .bottom) {
            Look.bg
            ScrollView {
                VStack(spacing: 0) {
                    LazyVGrid(columns: Array(repeating: GridItem(.fixed(c.width), spacing: 14), count: stage.columns), spacing: Stage.gap) {
                        ForEach(list) { t in
                            Card(browser: browser, stage: stage, tab: t).transition(.asymmetric(insertion: .opacity, removal: .opacity.combined(with: .scale(scale: 0.92))))
                                .onDrop(of: [.tab], delegate: Swap(browser: browser, stage: stage, tab: t))
                        }
                    }
                    if list.isEmpty { Text(stage.search.isEmpty ? "No tabs in this group" : "No tabs found").inter(17, 400, Look.dim).padding(.top, 90).transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.25).delay(0.22)), removal: .opacity.animation(.easeOut(duration: 0.1)))) }
                }
                .padding(.top, stage.above).padding(.bottom, stage.safe.bottom + 110).frame(maxWidth: .infinity).animation(Motion.move, value: list.map(\.id)).animation(Motion.move, value: stage.head)
            }
            .scrollPosition($stage.position).scrollIndicators(.hidden).scrollClipDisabled().scrollDismissesKeyboard(.immediately)
            .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y + $0.contentInsets.top } action: { _, y in stage.scroll = y }
            .modifier(Nearer(aim: stage.aim, t: Motion.calm ? 1 : stage.t))
            .id(browser.isPrivate)
            Look.bg.opacity(0.86).mask(LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom)).frame(height: stage.safe.bottom + 66).allowsHitTesting(false).opacity(stage.t)
            head.frame(maxHeight: .infinity, alignment: .top)
        }
        .opacity(stage.settled ? 1 : 0.999).onAppear { stage.built() }
        .onChange(of: stage.t) { if stage.t == 0 { typing = false } }
        .onChange(of: stage.carried) { typing = false }
        .alert(stage.naming?.group == nil ? "New group" : "Rename group", isPresented: Binding { stage.naming != nil } set: { if !$0 { stage.naming = nil } }, presenting: stage.naming) { n in
            TextField("Name", text: $name).onAppear { name = n.group?.name ?? "" }
            Button("Save") { save(n) }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: Search and groups

    private var head: some View {
        VStack(spacing: 8) {
            TextField("", text: $stage.search, prompt: Text(browser.isPrivate ? "Search private tabs" : "Search tabs").foregroundStyle(Look.dim))
                .inter(17).tint(Look.accent).multilineTextAlignment(.center).submitLabel(.go).textInputAutocapitalization(.never).autocorrectionDisabled().focused($typing)
                .onSubmit { if !stage.search.isEmpty, let t = stage.shown(browser).first { stage.close(browser, to: t) } }
                .padding(.horizontal, 48).frame(height: Stage.field).plate().contentShape(.capsule).onTapGesture { typing = true }
                .overlay(alignment: .trailing) { if !stage.search.isEmpty { Button { Feel.touch(0.3); stage.search = "" } label: { Icon("x", 17).foregroundStyle(Look.dim).frame(width: 48, height: Stage.field).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Clear") } }
            if stage.named { ViewThatFits(in: .horizontal) { names; ScrollView(.horizontal) { names }.scrollIndicators(.hidden).scrollClipDisabled() }.frame(height: Stage.names).opacity(stage.search.isEmpty ? 1 : 0.4).disabled(!stage.search.isEmpty).transition(.opacity) }
        }
        .frame(width: min(Look.column, max(0, stage.size.width - 2 * stage.side))).padding(.top, max(stage.safe.top, 20) + 6).padding(.bottom, 26)
        .frame(maxWidth: .infinity)
        .background { Look.bg.mask(LinearGradient(colors: [.black, .clear], startPoint: .init(x: 0.5, y: 0.78), endPoint: .bottom)) }
        .animation(Motion.move, value: stage.head).opacity(stage.t)
    }
    private var names: some View {
        HStack(spacing: 2) {
            word("All", nil)
            ForEach(browser.groups) { g in
                word(g.name, g.id).contextMenu {
                    Button("Rename") { stage.naming = .init(group: g) }
                    Button("Remove group") { withAnimation(Motion.move) { browser.removeGroup(g.id) } }
                    if !browser.inGroup(g.id).isEmpty { Button("Close its tabs", role: .destructive) { withAnimation(Motion.move) { browser.enter(g.id); browser.closeAll(private: false) } } }
                }
            }
            Button { Feel.touch(0.4); stage.naming = .init() } label: { Icon("plus", 19).foregroundStyle(Look.dim).frame(width: 42, height: Stage.names).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("New group")
        }
    }
    private func word(_ s: String, _ g: UUID?) -> some View {
        let on = browser.group == g, key = g?.uuidString ?? "all"
        return Button {
            guard !on else { return }
            Feel.step(); typing = false; withAnimation(Motion.move) { browser.enter(g) }
            stage.scroll = 0; withAnimation(Motion.move) { stage.position = ScrollPosition(y: 0) }
        } label: {
            Text(s).inter(16, on ? 560 : 400, on || stage.over == key ? Look.text : Look.dim).lineLimit(1).frame(maxWidth: 180).fixedSize().padding(.horizontal, 15).frame(height: Stage.names)
                .background { if stage.over == key { Capsule().fill(Look.raised) } else if on { Capsule().fill(Look.card2).matchedGeometryEffect(id: "on", in: spot) } }.contentShape(.capsule)
        }
        .buttonStyle(Quiet()).accessibilityAddTraits(on ? .isSelected : []).onDrop(of: [.tab], delegate: Into(browser: browser, stage: stage, group: g, key: key))
    }
    private func save(_ n: Stage.Naming) {
        withAnimation(Motion.move) { if let g = n.group { browser.rename(g.id, name) } else { let g = browser.addGroup(name, with: n.tab); if n.tab == nil { browser.enter(g.id) } } }
    }
}

struct Card: View {
    let browser: Browser, stage: Stage, tab: Tab
    /// How much lighter a home screen is here, so it stands out from what is behind it.
    static let lift = 0.06
    @State private var x: CGFloat = 0
    /// Thrown away it falls, and turns on its way down.
    @State private var y: CGFloat = 0
    @State private var far = false
    var body: some View {
        let c = stage.cell, mine = tab === browser.current, k = c.width / max(1, stage.size.width)
        VStack(spacing: 0) {
            Button { if !stage.pulling { stage.close(browser, to: tab) } } label: {
                Picture(tab: tab, stage: stage, shot: tab.card ?? tab.shot, room: c.height / k).frame(width: stage.size.width, height: stage.size.height)
                    .scaleEffect(k, anchor: .topLeading).frame(width: c.width, height: c.height, alignment: .topLeading)
                    .overlay { if tab.isPrivate, browser.sealed { Look.card } else if tab.atHome { Color.white.opacity(Self.lift) } }
                    .clipShape(.rect(cornerRadius: 22, style: .continuous)).contentShape(.rect(cornerRadius: 22))
            }
            .buttonStyle(Sink()).opacity(mine && !stage.settled && !Motion.calm ? 0 : 1).accessibilityLabel(tab.name)
            .contentShape([.contextMenuPreview, .dragPreview], .rect(cornerRadius: 22, style: .continuous))
            .contextMenu { more }
            .onDrag { carry() }
            HStack(spacing: 0) {
                Text(Address.short(tab.name, tab.host)).inter(15, mine ? 510 : 400, mine ? Look.text : Look.dim).lineLimit(1)
                Spacer(minLength: 4)
                Button { shut() } label: { Icon("x", 18).foregroundStyle(Look.dim).frame(width: 34, height: Stage.label).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Close \(tab.name)")
            }
            .padding(.leading, 6).frame(height: Stage.label).opacity(mine ? stage.t : 1)
        }
        .opacity(stage.carried == tab.id ? 0.35 : 1).animation(Motion.quick, value: stage.carried)
        // They lean away at the edges of the screen. Not with a scroll transition: that kept the other tabs small and dark for good.
        .visualEffect { [calm = Motion.calm] v, g in
            let f = g.frame(in: .scrollView(axis: .vertical)), room = g.bounds(of: .scrollView(axis: .vertical))?.height ?? 0
            let over = f.minY < 0 ? max(-1, f.minY / max(1, f.height)) : room > 0 && f.maxY > room ? min(1, (f.maxY - room) / max(1, f.height)) : 0, p = calm ? 0 : over
            return v.rotation3DEffect(.degrees(p * -20), axis: (1, 0, 0), anchor: p < 0 ? .bottom : .top, perspective: 0.6).scaleEffect(1 - abs(p) * 0.05).opacity(1 - abs(over) * 0.35)
        }
        .rotationEffect(.degrees(Motion.calm ? 0 : Double(x / c.width) * 11), anchor: .init(x: 0.5, y: 1.25)).offset(x: x, y: y).opacity(1 - min(1, max(0, abs(x) / c.width - 0.55) * 1.1)).zIndex(x == 0 ? 0 : 1)
        .gesture(Pan(.horizontal) { d in stage.pulls(true); x = d; if (abs(d) > c.width * 0.42) != far { far.toggle(); Feel.step() } } done: { d, v in stage.pulls(false); far = false; if abs(d) > c.width * 0.42 && d * v > -60 || abs(v) > 700 && d * v > 0 { shut(v) } else { withAnimation(.spring(duration: 0.42, bounce: 0.24)) { x = 0 } } })
    }

    /// Hold a tab to see this.
    @ViewBuilder private var more: some View {
        if let u = tab.url, !tab.atHome { Button("Copy link") { UIPasteboard.general.url = u; browser.tell("Copied", "check") } }
        if !tab.isPrivate {
            if browser.groups.isEmpty { Button("New group with this tab") { stage.naming = .init(tab: tab) } } else {
                Menu("Move to group") {
                    ForEach(browser.groups) { g in if g.id != tab.group { Button(g.name) { into(g.id) } } }
                    if tab.group != nil { Button("No group") { into(nil) } }
                    Button("New group") { stage.naming = .init(tab: tab) }
                }
            }
        }
        if browser.list.count > 1, stage.search.isEmpty { Button("Close other tabs", role: .destructive) { withAnimation(Motion.move) { browser.closeOthers(tab) } } }
        Button("Close tab", role: .destructive) { shut() }
    }
    private func into(_ g: UUID?) { Feel.touch(); withAnimation(Motion.move) { browser.move(tab, to: g) } }
    /// Only this app can take the tab, not another one on the screen.
    private func carry() -> NSItemProvider {
        let p = Carried(), id = tab.id; stage.carried = id
        p.registerDataRepresentation(forTypeIdentifier: UTType.tab.identifier, visibility: .ownProcess) { done in done(Data(id.uuidString.utf8), nil); return nil }
        p.ended = { Task { @MainActor in if stage.carried == id { stage.carried = nil; stage.over = nil } } }
        return p
    }
    /// It keeps the speed you threw it with, and falls.
    private func shut(_ v: CGFloat = -560) {
        Feel.touch(0.7)
        let last = browser.list.count == 1, w = stage.cell.width, way: CGFloat = v == 0 ? (x < 0 ? -1 : 1) : v < 0 ? -1 : 1, time = max(0.20, min(0.32, Double(w / max(500, abs(v))) + 0.08))
        if !Motion.calm { withAnimation(.easeIn(duration: time)) { y = 54 } }
        withAnimation(.easeOut(duration: time)) { x = way * max(w * 1.5, abs(x) + abs(v) * 0.16) } completion: {
            withAnimation(Motion.move) { browser.close(tab) }
            if last { stage.close(browser) }
        }
    }
}

/// All tabs come up from the depth, around the place where the page is going. This moves the whole list and not each tab:
/// a tab that the list builds in the middle of the movement would stay small and dark for good.
private struct Nearer: ViewModifier, Animatable {
    let aim: UnitPoint
    var t: CGFloat
    var animatableData: CGFloat { get { t } set { t = newValue } }
    func body(content: Content) -> some View { content.scaleEffect(0.84 + 0.16 * t, anchor: aim).opacity(0.2 + 0.8 * Double(t)) }
}

// MARK: Moving tabs

extension UTType { nonisolated static let tab = UTType(exportedAs: "se.aphelion.tab") }

/// iOS doesn't say when a tab was let go outside of everything. But then it throws this away.
nonisolated final class Carried: NSItemProvider, @unchecked Sendable {
    var ended: (@Sendable () -> Void)?
    deinit { ended?() }
}

/// The tab you hold takes the place of the one it is over.
private struct Swap: DropDelegate {
    let browser: Browser, stage: Stage, tab: Tab
    func validateDrop(info: DropInfo) -> Bool { stage.carried != nil && stage.search.isEmpty }
    func dropEntered(info: DropInfo) { guard let id = stage.carried, id != tab.id, stage.search.isEmpty else { return }; Feel.step(); withAnimation(Motion.move) { browser.move(id, onto: tab.id) } }
    func dropUpdated(info: DropInfo) -> DropProposal? { DropProposal(operation: .move) }
    func performDrop(info: DropInfo) -> Bool { Feel.touch(0.5); stage.carried = nil; return true }
}

/// Let it go over the name of a group, and it goes there.
private struct Into: DropDelegate {
    let browser: Browser, stage: Stage, group: UUID?, key: String
    func validateDrop(info: DropInfo) -> Bool { stage.carried != nil }
    func dropEntered(info: DropInfo) { Feel.step(); withAnimation(Motion.quick) { stage.over = key } }
    func dropExited(info: DropInfo) { if stage.over == key { withAnimation(Motion.quick) { stage.over = nil } } }
    func dropUpdated(info: DropInfo) -> DropProposal? { DropProposal(operation: .move) }
    func performDrop(info: DropInfo) -> Bool {
        defer { stage.carried = nil; stage.over = nil }
        guard let t = browser.tabs.first(where: { $0.id == stage.carried }) else { return false }
        Feel.land(); withAnimation(Motion.move) { browser.move(t, to: group) }; return true
    }
}

/// A swipe along one line. It leaves the other direction alone, and what lies under the finger isn't pressed.
struct Pan: UIGestureRecognizerRepresentable {
    let axis: Axis, moved: (CGFloat) -> Void, done: (CGFloat, CGFloat) -> Void
    /// Only fingers that land above this line of the screen count, and there it goes before scrolling.
    var above: CGFloat?
    init(_ axis: Axis, above: CGFloat? = nil, moved: @escaping (CGFloat) -> Void, done: @escaping (CGFloat, CGFloat) -> Void) { self.axis = axis; self.above = above; self.moved = moved; self.done = done }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Judge { Judge(axis) }
    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer { let g = UIPanGestureRecognizer(); g.delegate = context.coordinator; g.maximumNumberOfTouches = 1; context.coordinator.above = above; return g }
    func updateUIGestureRecognizer(_ g: UIPanGestureRecognizer, context: Context) { context.coordinator.above = above }
    func handleUIGestureRecognizerAction(_ g: UIPanGestureRecognizer, context: Context) {
        let w = g.view?.window ?? g.view, d = g.translation(in: w), v = g.velocity(in: w), flat = axis == .horizontal
        switch g.state { case .changed: moved(flat ? d.x : d.y); case .ended: done(flat ? d.x : d.y, flat ? v.x : v.y); case .cancelled, .failed: done(0, 0); default: break }
    }
    final class Judge: NSObject, UIGestureRecognizerDelegate {
        let axis: Axis
        var above: CGFloat?
        init(_ a: Axis) { axis = a }
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool { above.map { touch.location(in: nil).y < $0 } ?? true }
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool { above != nil && other is UIPanGestureRecognizer }
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool { guard let v = (g as? UIPanGestureRecognizer)?.velocity(in: g.view) else { return false }; return axis == .horizontal ? abs(v.x) > abs(v.y) * 1.3 : abs(v.y) > abs(v.x) * 1.1 }
    }
}
