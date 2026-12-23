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
            .id(browser.isPrivate)
            foot
            head.frame(maxHeight: .infinity, alignment: .top)
        }
        .opacity(stage.settled ? 1 : 0.999)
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
                .padding(.horizontal, 48).frame(height: Stage.field).background(Look.card2, in: .capsule).contentShape(.capsule).onTapGesture { typing = true }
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

    // MARK: Below

    private var foot: some View {
        HStack {
            Button(browser.isPrivate ? "Tabs" : "Private") { swap() }.buttonStyle(Quiet()).inter(17, 400, Look.mid).frame(width: 96, height: 52, alignment: .leading)
            Spacer()
            Menu {
                Button("New private tab") { add(true) }
                if !browser.isPrivate { Button("New group") { stage.naming = .init() } }
                if !browser.isPrivate, !browser.closed.isEmpty { Menu("Closed tabs") { ForEach(Array(browser.closed.enumerated()), id: \.offset) { i, x in Button(x.title) { browser.reopen(i); stage.close(browser) } } } }
                if !browser.list.isEmpty { Button(browser.isPrivate || browser.group == nil ? "Close all tabs" : "Close all in this group", role: .destructive) { withAnimation(Motion.move) { browser.closeAll(private: browser.isPrivate) } } }
            } label: { Icon("plus", 28).foregroundStyle(Look.bg).frame(width: 60, height: 60).background(Look.button, in: .circle).contentShape(.circle) } primaryAction: { add(browser.isPrivate) }
                .accessibilityLabel("New tab")
            Spacer()
            Button("Done") { stage.close(browser) }.buttonStyle(Quiet()).inter(17, 510).frame(width: 96, height: 52, alignment: .trailing)
        }
        .padding(.horizontal, 28).frame(maxWidth: Look.column).padding(.bottom, max(12, stage.safe.bottom - 2)).padding(.top, 26)
        .frame(maxWidth: .infinity)
        .background { Look.bg.mask(LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .init(x: 0.5, y: 0.4))) }
        .opacity(stage.t)
    }

    private func swap() {
        Feel.touch(0.4); typing = false
        withAnimation(Motion.quick) { stage.search = ""; browser.show(private: !browser.isPrivate) }
        stage.scroll = 0; stage.position = ScrollPosition(y: 0)
    }
    private func add(_ p: Bool) {
        typing = false; stage.search = ""
        browser.newTab(private: p)
        stage.close(browser)
    }
}

struct Card: View {
    let browser: Browser, stage: Stage, tab: Tab
    /// How much lighter a home screen is here, so it stands out from what is behind it.
    static let lift = 0.06
    @State private var x: CGFloat = 0
    @State private var far = false
    var body: some View {
        let c = stage.cell, mine = tab === browser.current, k = c.width / max(1, stage.size.width)
        VStack(spacing: 0) {
            Button { stage.close(browser, to: tab) } label: {
                Picture(tab: tab, stage: stage).frame(width: stage.size.width, height: stage.size.height)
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
        .offset(x: x).opacity(1 - min(1, abs(x) / (c.width * 1.3)))
        .gesture(Sideways { d in x = d < 0 ? d : d / 5; if (d < -c.width * 0.42) != far { far.toggle(); Feel.step() } } done: { d, v in far = false; if d < -c.width * 0.42 || v < -700 { shut() } else { withAnimation(Motion.move) { x = 0 } } })
    }

    /// Hold a tab to see this.
    @ViewBuilder private var more: some View {
        if let u = tab.url, !tab.atHome { Button("Copy link") { UIPasteboard.general.url = u; browser.tell("Copied") } }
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
    private func shut() {
        Feel.touch(0.7)
        let last = browser.list.count == 1
        withAnimation(.smooth(duration: 0.2)) { x = -stage.cell.width * 1.3 } completion: {
            withAnimation(Motion.move) { browser.close(tab) }
            if last { stage.close(browser) }
        }
    }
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

/// A sideways swipe that leaves scrolling up and down alone.
struct Sideways: UIGestureRecognizerRepresentable {
    let moved: (CGFloat) -> Void, done: (CGFloat, CGFloat) -> Void
    init(moved: @escaping (CGFloat) -> Void, done: @escaping (CGFloat, CGFloat) -> Void) { self.moved = moved; self.done = done }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Judge { Judge() }
    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer { let g = UIPanGestureRecognizer(); g.delegate = context.coordinator; return g }
    func handleUIGestureRecognizerAction(_ g: UIPanGestureRecognizer, context: Context) {
        let d = g.translation(in: g.view).x
        switch g.state { case .changed: moved(d); case .ended, .cancelled, .failed: done(d, g.velocity(in: g.view).x); default: break }
    }
    final class Judge: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool { guard let v = (g as? UIPanGestureRecognizer)?.velocity(in: g.view) else { return false }; return abs(v.x) > abs(v.y) * 1.3 }
    }
}
