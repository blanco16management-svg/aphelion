import SwiftUI

/// The bar at your thumb. Swipe it sideways for the next tab, up for all tabs.
/// It gets small as far as you scroll, gives way under your finger, and among all tabs it holds what belongs to all of them.
struct Bar: View {
    let browser: Browser, stage: Stage
    @State private var finger = Finger()
    @State private var text = ""
    @State private var pick: TextSelection?
    @State private var touched = false
    @State private var shorter = false
    /// The keyboard has been up since you started typing.
    @State private var held = false
    @State private var turned = 0.0
    /// How wide the name of the page is. The small bar is just wide enough for it.
    @State private var name: CGFloat = 120
    @FocusState private var on: Bool
    @ScaledMetric(relativeTo: .body) private var grow: CGFloat = 1
    private var tab: Tab { browser.current }
    private var shelf: Bool { stage.shelf }

    // MARK: Its shape

    private static let gap: CGFloat = 8
    /// 0 is the whole bar, 1 is the small one.
    private var k: CGFloat { browser.typing || shelf ? 0 : tab.tight }
    private func mix(_ a: CGFloat, _ b: CGFloat) -> CGFloat { a + (b - a) * k }
    private var full: CGFloat { 52 * min(1.25, grow) }
    private var high: CGFloat { mix(full, 34) }
    private var wide: CGFloat { max(120, min(Look.column, stage.size.width - stage.safe.leading - stage.safe.trailing - 40)) }
    private var back: Bool { !browser.typing && !shelf && tab.canBack }
    /// The same for the round buttons, which also make room for what belongs to all tabs.
    private var beside: CGFloat { shelf ? 1 : k }
    /// The room of a round button beside the field, with the gap to it.
    private var side: CGFloat { full + Self.gap }
    private var field: CGFloat { let whole = wide - (back ? side : 0) - (shelf ? 0 : side); return mix(whole, min(whole, name * 14 / 17 + 36)) }
    /// How far the next name is away.
    private var step: CGFloat { field * 0.46 }
    /// Where the field is when the bar is whole and nothing pulls on it. Pages and panels come out of there.
    private func plate(_ row: CGRect) -> CGRect { let lead = tab.canBack ? side : 0; return CGRect(x: row.midX - wide / 2 + lead, y: row.maxY - full, width: wide - lead - side, height: full) }

    var body: some View {
        let found = browser.typing && touched ? Suggestion.find(text, visits: browser.isPrivate ? [] : browser.history.visits, keys: browser.isPrivate ? [] : browser.history.keys, favorites: browser.prefs.favorites, tabs: browser.others(browser.isPrivate).filter { $0 !== tab && !$0.atHome }.compactMap { t in t.url.map { (t.id, t.name, $0) } }, engine: browser.engine) : (list: [], rest: nil)
        let rest = shorter ? nil : found.rest
        VStack(spacing: 10) {
            if browser.typing { answers(found.list) }
            HStack(spacing: 0) {
                if !browser.typing, tab.canBack { backward.modifier(Piece(finger: finger, give: 0.92)).modifier(Shy(k: beside, side: side, edge: .leading)).transition(Self.come) }
                middle(rest, found.list).modifier(Piece(finger: finger, give: 0.975))
                if browser.typing {
                    Button { leave() } label: { round("x", 22) }.buttonStyle(Quiet()).accessibilityLabel("Cancel").modifier(Piece(finger: finger, give: 0.92)).frame(width: side, alignment: .trailing).transition(Self.come)
                } else {
                    Menu { more } label: { Color.clear.frame(width: full, height: full).contentShape(.circle) } primaryAction: { stage.open(browser) }
                        .accessibilityLabel("All tabs, \(browser.list.count) open").modifier(Piece(finger: finger, give: 0.92)).modifier(Shy(k: beside, side: side, edge: .trailing)).transition(Self.come)
                }
            }
            .frame(maxWidth: .infinity)
            .overlay(alignment: .center) { knob }
            // One piece: whatever moves inside it, the lift takes all of it along at once.
            .geometryGroup().offset(y: 8 * k - (Motion.calm ? 0 : stage.raised))
            .frame(height: full, alignment: .bottom).gesture(Watch(finger: finger))
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { row = $0 }
            // What comes and goes in the bar moves together with it.
            .frame(maxWidth: Look.column).geometryGroup()
        }
        .padding(.horizontal, 20).padding(.bottom, browser.typing || stage.safe.bottom == 0 ? 10 : -6)
        .animation(Motion.move, value: browser.typing).animation(Motion.move, value: tab.canBack)
        .onChange(of: browser.typing || shelf ? .null : plate(row), initial: true) { _, p in if !p.isNull, stage.plate != p { stage.plate = p } }
        .onChange(of: browser.typing) { if browser.typing { begin() } else { on = false } }
        .onChange(of: on) { if on { held = true } else if held, browser.typing { Task { try? await Task.sleep(for: .milliseconds(80)); if !on, browser.typing { leave() } } } }
        .onChange(of: text) { old, new in if browser.typing, on { touched = true; shorter = new.count < old.count } }
    }
    @State private var row = CGRect.zero
    private static let come = AnyTransition.opacity.combined(with: .scale(scale: 0.7))

    private func round(_ n: String, _ s: CGFloat) -> some View { Icon(n, s).foregroundStyle(Look.text).frame(width: full, height: full).contentShape(.circle) }
    private var backward: some View {
        Menu { ForEach(Array((tab.web?.backForwardList.backList.suffix(8) ?? []).reversed().enumerated()), id: \.offset) { _, i in Button(i.title?.isEmpty == false ? i.title! : Address.host(i.url)) { tab.web?.go(to: i) } } } label: { round("back", 24) } primaryAction: { Feel.touch(0.4); withAnimation(Motion.move) { tab.back() } }
            .accessibilityLabel("Back")
    }
    /// The white piece. It carries the number of your tabs, and on the way to all of them it glides to the middle and becomes the plus.
    private var knob: some View {
        let n = browser.list.count, long = n > 99, size: CGFloat = shelf ? 40 : 23, right = wide / 2 - full / 2
        return ZStack {
            Knob(corner: shelf ? 20 : 7).frame(width: long && !shelf ? 32 : size, height: size)
            Text("\(n)").font(Font(UIFont.inter(long ? 11 : 15, 590))).foregroundStyle(Look.bg).contentTransition(.numericText()).animation(Motion.quick, value: n).opacity(shelf ? 0 : 1)
            Icon("plus", 22).foregroundStyle(Look.bg).opacity(shelf ? 1 : 0).rotationEffect(.degrees(shelf || Motion.calm ? 0 : -90))
        }
        .keyframeAnimator(initialValue: 1.0, trigger: n) { v, k in v.scaleEffect(k) } keyframes: { _ in CubicKeyframe(Motion.calm || shelf ? 1 : 1.16, duration: 0.12); CubicKeyframe(1, duration: 0.3) }
        .modifier(Pushed(finger: finger, middle: CGPoint(x: row.midX + (shelf ? 0 : right), y: row.midY), reach: full / 2 + 4))
        .scaleEffect(browser.typing ? 0.6 : 1 - 0.6 * k).opacity(browser.typing ? 0 : Double(1 - 2 * k))
        // While the bar gets small, it stays on its button.
        .offset(x: shelf ? 0 : (field + (back ? 2 : 1) * side * (1 - k)) / 2 - full / 2)
        .allowsHitTesting(false).accessibilityHidden(true)
    }
    @ViewBuilder private var more: some View {
        Button("New tab") { browser.newTab() }
        Button("New private tab") { browser.newTab(private: true) }
        if !browser.closed.isEmpty { Menu("Closed tabs") { ForEach(Array(browser.closed.enumerated()), id: \.offset) { i, c in Button(c.title) { browser.reopen(i) } } } }
        Button("Close this tab", role: .destructive) { withAnimation(Motion.move) { browser.close(tab) } }
    }

    // MARK: The field

    @ViewBuilder private func middle(_ rest: String?, _ list: [Suggestion]) -> some View {
        ZStack {
            if browser.typing {
                TextField("", text: $text, selection: $pick, prompt: Text("Search or type a site").foregroundStyle(.clear))
                    .inter(17).tint(Look.accent).keyboardType(.webSearch).submitLabel(.go).textInputAutocapitalization(.never).autocorrectionDisabled().focused($on)
                    .onSubmit { go(rest, list) }
                    .overlay(alignment: .leading) { if let rest { Text("\(Text(text).foregroundStyle(.clear))\(Text(rest).foregroundStyle(Look.dim))").inter(17).lineLimit(1).truncationMode(.tail).allowsHitTesting(false).accessibilityHidden(true) } }
                    .padding(.leading, 24).padding(.trailing, text.isEmpty ? 24 : 50)
                    .overlay(alignment: .trailing) { if !text.isEmpty { Button { text = ""; touched = true } label: { Icon("x", 17).foregroundStyle(Look.dim).frame(width: 50, height: high) }.buttonStyle(Quiet()).accessibilityLabel("Clear") } }
                    .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.2).delay(tab.atHome ? 0 : 0.1)), removal: .opacity.animation(.easeOut(duration: 0.1))))
            } else if shelf {
                all.transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.26).delay(0.08)), removal: .opacity.animation(.easeOut(duration: 0.1))))
            } else {
                Menu {
                    if let u = tab.url, !tab.atHome { Button("Copy link") { UIPasteboard.general.url = u; browser.tell("Copied", "check") }; Button("Share") { browser.sharing = Shared(url: u, quiet: browser.isPrivate) } }
                    if UIPasteboard.general.hasStrings || UIPasteboard.general.hasURLs { Button("Paste and go") { if let s = UIPasteboard.general.string ?? UIPasteboard.general.url?.absoluteString { browser.go(s) } } }
                } label: {
                    Words(name: tab.atHome && !tab.leaving ? " " : shown, note: tab.atHome && !tab.leaving ? nil : caption, dim: false, k: k, grow: grow)
                        .animation(nil, value: tab.id).modifier(Slid(stage: stage, step: step, by: 0))
                        .padding(.horizontal, mix(48, 12)).frame(maxWidth: .infinity).frame(height: high).mask { Fade(on: stage.slide != 0) }.contentShape(.capsule)
                } primaryAction: { Feel.touch(0.3); if tab.small { tab.small = false } else { withAnimation(Motion.move) { browser.typing = true } } }
                .buttonStyle(Quiet()).accessibilityLabel(tab.atHome ? browser.isPrivate ? "Search or type a site, private" : "Search or type a site" : "Address, \(shown)")
                .overlay { Beside(browser: browser, stage: stage, step: step, grow: grow).mask { Fade() } }
                .overlay(alignment: .leading) { Button { Feel.touch(0.4); browser.panel = .menu } label: { Icon("menu").foregroundStyle(Look.mid).frame(width: 52, height: full).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Menu").modifier(Shy(k: k)) }
                .overlay(alignment: .trailing) {
                    if !tab.atHome || tab.leaving {
                        Button { Feel.touch(0.4); if tab.loading { tab.stop() } else { withAnimation(.smooth(duration: 0.6)) { turned += 360 }; tab.reload() } } label: {
                            ZStack { if tab.loading { Icon("x", 20).transition(.blurReplace) } else { Icon("reload", 20).rotationEffect(.degrees(Motion.calm ? 0 : turned)).transition(.blurReplace) } }
                                .animation(Motion.quick, value: tab.loading).foregroundStyle(Look.mid).frame(width: 52, height: full).contentShape(.rect)
                        }.buttonStyle(Quiet()).accessibilityLabel(tab.loading ? "Stop" : "Reload").modifier(Shy(k: k))
                    }
                }
                .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.2).delay(0.1)), removal: .opacity.animation(.easeOut(duration: 0.1))))
            }
            // One label for both: it glides from the middle to where you type.
            Words(name: "Search or type a site", note: browser.typing ? nil : caption, dim: true, k: 0, grow: grow)
                .animation(nil, value: tab.id).modifier(Slid(stage: stage, step: step, by: 0)).padding(.horizontal, browser.typing ? 24 : 48)
                .frame(maxWidth: .infinity, alignment: browser.typing ? .leading : .center).mask { Fade(on: stage.slide != 0) }.opacity(!shelf && (browser.typing ? text.isEmpty : tab.atHome && !tab.leaving) ? 1 : 0).animation(nil, value: tab.id)
                .allowsHitTesting(false).accessibilityHidden(true)
        }
        .background { Text(shown).inter(17).lineLimit(1).fixedSize().hidden().accessibilityHidden(true).onGeometryChange(for: CGFloat.self) { $0.size.width } action: { name = $0 } }
        // The field fills up while a page loads, on phones without an island.
        .background(alignment: .leading) { GeometryReader { g in Rectangle().fill(.white.opacity(tab.loading && !browser.typing && Island.place(stage.size, stage.safe.top) == nil ? 0.11 : 0)).frame(width: g.size.width * tab.progress).animation(.smooth(duration: 0.5), value: tab.progress).animation(.easeOut(duration: 0.35), value: tab.loading) }.clipShape(.capsule) }
        .frame(width: field, height: high).clipShape(.capsule)
        .gesture(Stroke(on: !browser.typing && !stage.there) { stage.drag($0, browser) } done: { stage.drop($0, $1, browser) })
    }

    /// What belongs to all tabs. The plus itself is the white piece above it.
    private var all: some View {
        HStack(spacing: 0) {
            Button(browser.isPrivate ? "Tabs" : "Private") { swap() }.buttonStyle(Quiet()).inter(17, 400, Look.mid).frame(width: 108, height: full)
            Spacer(minLength: 0)
            Menu {
                Button("New private tab") { add(true) }
                if !browser.isPrivate { Button("New group") { stage.naming = .init() } }
                if !browser.isPrivate, !browser.closed.isEmpty { Menu("Closed tabs") { ForEach(Array(browser.closed.enumerated()), id: \.offset) { i, x in Button(x.title) { browser.reopen(i); stage.close(browser) } } } }
                if !browser.list.isEmpty { Button(browser.isPrivate || browser.group == nil ? "Close all tabs" : "Close all in this group", role: .destructive) { withAnimation(Motion.move) { browser.closeAll(private: browser.isPrivate) } } }
            } label: { Color.clear.frame(width: 64, height: full).contentShape(.rect) } primaryAction: { add(browser.isPrivate) }.accessibilityLabel("New tab")
            Spacer(minLength: 0)
            Button("Done") { stage.close(browser) }.buttonStyle(Quiet()).inter(17, 510).frame(width: 108, height: full)
        }
        .disabled(!stage.there)
    }
    private func quiet() { UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil) }
    private func swap() {
        Feel.touch(0.4); quiet()
        withAnimation(Motion.quick) { stage.search = ""; browser.show(private: !browser.isPrivate) }
        stage.scroll = 0; stage.position = ScrollPosition(y: 0)
    }
    private func add(_ p: Bool) { quiet(); stage.search = ""; browser.newTab(private: p); stage.close(browser) }

    private var shown: String { Self.name(tab) }
    private var caption: String? { Self.note(tab, browser) }
    fileprivate static func name(_ t: Tab) -> String { t.atHome && !t.leaving ? "Search or type a site" : t.url.flatMap(Address.words) ?? t.host }
    fileprivate static func note(_ t: Tab, _ b: Browser) -> String? {
        let open = !t.atHome && !t.secure
        if b.isPrivate { let n = b.prefs.tor ? "Tor" : "Private"; return open ? "\(n), not secure" : n }
        return open ? "Not secure" : nil
    }

    private func begin() {
        text = tab.atHome ? "" : tab.url.map(Address.plain) ?? ""
        touched = false; shorter = false; held = false; on = true
        // Right after closing, the field may not be back yet. Then ask again.
        Task { for _ in 0..<12 { try? await Task.sleep(for: .milliseconds(50)); guard browser.typing, !held else { return }; on = true } }
        if !text.isEmpty { Task { try? await Task.sleep(for: .milliseconds(60)); pick = TextSelection(range: text.startIndex..<text.endIndex) } }
    }
    private func leave() { on = false; withAnimation(Motion.move) { browser.typing = false } }
    private func go(_ rest: String?, _ list: [Suggestion]) {
        guard !text.trimmingCharacters(in: .whitespaces).isEmpty else { return leave() }
        Feel.touch(); on = false; stage.origin = nil
        withAnimation(Motion.move) { if rest != nil, let s = list.first { browser.go(s.url) } else { browser.go(text); browser.typing = false } }
    }

    // MARK: Answers

    /// The best one is closest to your thumb.
    @ViewBuilder private func answers(_ list: [Suggestion]) -> some View {
        VStack(spacing: 0) {
            if list.isEmpty {
                if !tab.atHome || touched { Flow(space: 0, line: 18) { ForEach(browser.prefs.favorites.prefix(8)) { f in Button { Feel.touch(); stage.origin = nil; withAnimation(Motion.move) { browser.go(f.url) } } label: { SiteCell(favorite: f, width: min(92, ((stage.size.width - 44) / 4).rounded(.down))) }.buttonStyle(Quiet()) } }.padding(.bottom, 16).transition(.opacity) }
            } else {
                ForEach(list.reversed()) { s in
                    Button { pickOne(s) } label: {
                        HStack(spacing: 16) {
                            Icon(s.icon).foregroundStyle(Look.dim)
                            Text(s.title).inter(17, s.id == list.first?.id ? 510 : 400, s.id == list.first?.id ? Look.text : Look.mid).lineLimit(1)
                            Spacer(minLength: 8)
                            if let d = detail(s) { Text(d).inter(15, 400, Look.dim) }
                        }.padding(.horizontal, 10).frame(minHeight: 52).contentShape(.rect)
                    }.buttonStyle(Quiet()).transition(.opacity)
                }
            }
        }
        .frame(maxWidth: Look.column).animation(Motion.quick, value: list)
    }
    private func detail(_ s: Suggestion) -> String? { switch s.kind { case .tab: "Open tab"; case .history: "History"; case .speed: "Aphelion"; default: nil } }
    private func pickOne(_ s: Suggestion) {
        Feel.touch(); on = false; stage.origin = nil
        if s.kind == .speed { return browser.speed() }
        withAnimation(Motion.move) { if case .tab(let id) = s.kind, let t = browser.others(browser.isPrivate).first(where: { $0.id == id }) { browser.typing = false; browser.select(t) } else { browser.go(s.url) } }
    }
}

// MARK: What it is made of

/// A name, and under it what you should know about the page. The second line goes first when the bar gets small.
private struct Words: View {
    let name: String, note: String?, dim: Bool, k: CGFloat, grow: CGFloat
    var body: some View {
        VStack(spacing: 0) {
            Text(name).inter(17, 400, dim ? Look.dim : Look.text).lineLimit(1).minimumScaleFactor(0.75).contentTransition(.opacity)
            if let note { Text(note).inter(12, 400, Look.dim).lineLimit(1).frame(height: 15 * grow * (1 - k)).opacity(1 - 2.4 * k) }
        }
        .scaleEffect(1 - k * 3 / 17)
    }
}

/// The names move with the pages, on a wheel: the one you leave turns away while the next one turns towards you.
private struct Slid: ViewModifier {
    let stage: Stage, step: CGFloat, by: CGFloat
    func body(content: Content) -> some View {
        let far = by + stage.slide / max(1, stage.size.width + 14), calm = Motion.calm
        content.rotation3DEffect(.degrees(calm ? 0 : Double(far) * 46), axis: (0, 1, 0), perspective: 0.5).offset(x: far * step).opacity(1 - pow(min(1, abs(Double(far))), 1.7))
    }
}
/// Names are gone before they reach the buttons at both ends.
struct Fade: View {
    var on = true
    var body: some View { HStack(spacing: 0) { LinearGradient(stops: [.init(color: .white.opacity(on ? 0 : 1), location: 0.5), .init(color: .white, location: 1)], startPoint: .leading, endPoint: .trailing).frame(width: 58); Rectangle(); LinearGradient(stops: [.init(color: .white, location: 0), .init(color: .white.opacity(on ? 0 : 1), location: 0.5)], startPoint: .leading, endPoint: .trailing).frame(width: 58) } }
}
private struct Beside: View {
    let browser: Browser, stage: Stage, step: CGFloat, grow: CGFloat
    var body: some View {
        if stage.slide != 0 {
            let way = stage.slide < 0 ? 1 : -1, next = browser.place + way, l = browser.list, t = l.indices.contains(next) ? l[next] : nil
            if t != nil || next >= l.count && !browser.current.atHome {
                Words(name: t.map(Bar.name) ?? "Search or type a site", note: t.flatMap { Bar.note($0, browser) } ?? (browser.isPrivate ? "Private" : nil), dim: t?.atHome ?? true, k: 0, grow: grow)
                    .padding(.horizontal, 48).modifier(Slid(stage: stage, step: step, by: CGFloat(way))).allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }
}

/// Makes room while the bar gets small, and is gone when it is.
private struct Shy: ViewModifier {
    let k: CGFloat
    var side: CGFloat?, edge = HorizontalEdge.leading
    func body(content: Content) -> some View {
        content.scaleEffect(max(0.01, 1 - k)).opacity(1 - 1.6 * k).frame(width: side.map { max(0, $0 * (1 - k)) }, alignment: edge == .leading ? .leading : .trailing)
            .allowsHitTesting(k < 0.4).veiled(k > 0.4)
    }
}
/// The white piece goes down with the button it lies on.
private struct Pushed: ViewModifier {
    let finger: Finger, middle: CGPoint, reach: CGFloat
    func body(content: Content) -> some View {
        let on = finger.on && hypot(finger.start.x - middle.x, finger.start.y - middle.y) < reach && !Motion.calm
        content.scaleEffect(on ? 0.86 : 1).animation(on ? .easeOut(duration: 0.11) : .smooth(duration: 0.38), value: on)
    }
}
