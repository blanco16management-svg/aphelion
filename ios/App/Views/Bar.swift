import SwiftUI

/// The bar at your thumb. Swipe it sideways for the next tab, up for all tabs.
struct Bar: View {
    let browser: Browser, stage: Stage
    @Namespace private var glass
    @State private var text = ""
    @State private var pick: TextSelection?
    @State private var touched = false
    @State private var shorter = false
    /// The keyboard has been up since you started typing.
    @State private var held = false
    @State private var turned = 0.0
    @FocusState private var on: Bool
    @ScaledMetric(relativeTo: .body) private var grow: CGFloat = 1
    private var tab: Tab { browser.current }
    private var small: Bool { tab.small && !browser.typing }
    private var high: CGFloat { small ? 34 : 52 * min(1.25, grow) }

    var body: some View {
        let found = browser.typing && touched ? Suggestion.find(text, visits: browser.isPrivate ? [] : browser.history.visits, keys: browser.isPrivate ? [] : browser.history.keys, favorites: browser.prefs.favorites, tabs: browser.others(browser.isPrivate).filter { $0 !== tab && !$0.atHome }.compactMap { t in t.url.map { (t.id, t.name, $0) } }, engine: Engine.named(browser.prefs.engine)) : (list: [], rest: nil)
        let rest = shorter ? nil : found.rest
        VStack(spacing: 10) {
            if browser.typing { answers(found.list) }
            GlassEffectContainer(spacing: 6) {
                HStack(spacing: 8) {
                    if !browser.typing, !small, tab.canBack {
                        Menu { ForEach(Array((tab.web?.backForwardList.backList.suffix(8) ?? []).reversed().enumerated()), id: \.offset) { _, i in Button(i.title?.isEmpty == false ? i.title! : Address.host(i.url)) { tab.web?.go(to: i) } } } label: { round("back", 24) } primaryAction: { Feel.touch(0.4); withAnimation(Motion.move) { tab.back() } }
                            .accessibilityLabel("Back").glassEffect(plate, in: .capsule).glassEffectID("back", in: glass).glassEffectTransition(.matchedGeometry)
                    }
                    field(rest, found.list).glassEffect(plate, in: .capsule).glassEffectID("field", in: glass)
                    if browser.typing {
                        Button { leave() } label: { round("x", 22) }.accessibilityLabel("Cancel").glassEffect(plate, in: .capsule).glassEffectID("end", in: glass)
                    } else if !small {
                        Menu { more } label: { count } primaryAction: { stage.open(browser) }
                            .accessibilityLabel("All tabs, \(browser.list.count) open").glassEffect(plate, in: .capsule).glassEffectID("end", in: glass)
                    }
                }
            }
            // What comes and goes in the bar moves together with it.
            .frame(maxWidth: Look.column).geometryGroup()
        }
        .padding(.horizontal, 20).padding(.bottom, browser.typing ? 10 : small ? -14 : -6)
        .animation(Motion.move, value: small).animation(Motion.move, value: browser.typing).animation(Motion.move, value: tab.canBack)
        .onChange(of: browser.typing) { if browser.typing { begin() } else { on = false } }
        .onChange(of: on) { if on { held = true } else if held, browser.typing { Task { try? await Task.sleep(for: .milliseconds(80)); if !on, browser.typing { leave() } } } }
        .onChange(of: text) { old, new in if browser.typing, on { touched = true; shorter = new.count < old.count } }
    }

    private var plate: Glass { .regular.tint(Look.card.opacity(0.9)).interactive() }
    private func round(_ n: String, _ s: CGFloat) -> some View { Icon(n, s).foregroundStyle(Look.text).frame(width: high, height: high).contentShape(.circle) }
    private var count: some View {
        Text("\(browser.list.count)").font(Font(UIFont.inter(browser.list.count > 99 ? 11 : 15, 590))).foregroundStyle(Look.bg).contentTransition(.numericText()).frame(minWidth: 23, minHeight: 23).padding(.horizontal, browser.list.count > 99 ? 3 : 0).background(Look.text, in: .rect(cornerRadius: 7))
            .keyframeAnimator(initialValue: 1.0, trigger: browser.list.count) { v, k in v.scaleEffect(k) } keyframes: { _ in CubicKeyframe(Motion.calm ? 1 : 1.16, duration: 0.12); CubicKeyframe(1, duration: 0.3) }.animation(Motion.quick, value: browser.list.count).frame(width: high, height: high).contentShape(.circle)
    }
    @ViewBuilder private var more: some View {
        Button("New tab") { browser.newTab() }
        Button("New private tab") { browser.newTab(private: true) }
        if !browser.closed.isEmpty { Menu("Closed tabs") { ForEach(Array(browser.closed.enumerated()), id: \.offset) { i, c in Button(c.title) { browser.reopen(i) } } } }
        Button("Close this tab", role: .destructive) { withAnimation(Motion.move) { browser.close(tab) } }
    }

    // MARK: The field

    @ViewBuilder private func field(_ rest: String?, _ list: [Suggestion]) -> some View {
        ZStack {
            if browser.typing {
                TextField("", text: $text, selection: $pick, prompt: Text("Search or type a site").foregroundStyle(.clear))
                    .inter(17).tint(Look.accent).keyboardType(.webSearch).submitLabel(.go).textInputAutocapitalization(.never).autocorrectionDisabled().focused($on)
                    .onSubmit { go(rest, list) }
                    .overlay(alignment: .leading) { if let rest { Text("\(Text(text).foregroundStyle(.clear))\(Text(rest).foregroundStyle(Look.dim))").inter(17).lineLimit(1).truncationMode(.tail).allowsHitTesting(false).accessibilityHidden(true) } }
                    .padding(.leading, 24).padding(.trailing, text.isEmpty ? 24 : 50)
                    .overlay(alignment: .trailing) { if !text.isEmpty { Button { text = ""; touched = true } label: { Icon("x", 17).foregroundStyle(Look.dim).frame(width: 50, height: high) }.buttonStyle(Quiet()).accessibilityLabel("Clear") } }
                    .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.2).delay(tab.atHome ? 0 : 0.1)), removal: .opacity.animation(.easeOut(duration: 0.1))))
            } else {
                Button { Feel.touch(0.4); if small { withAnimation(Motion.move) { tab.small = false } } else { withAnimation(Motion.move) { browser.typing = true } } } label: {
                    VStack(spacing: 0) {
                        Text(shown).inter(small ? 14 : 17, small ? 510 : 400, tab.atHome && !tab.leaving ? .clear : Look.text).lineLimit(1).minimumScaleFactor(0.75).contentTransition(.opacity)
                        if !small, !tab.atHome || tab.leaving, let c = caption { Text(c).inter(12, 400, Look.dim) }
                    }
                    .padding(.horizontal, small ? 18 : 48).frame(maxWidth: small ? nil : .infinity).frame(height: high).contentShape(.capsule)
                }
                .buttonStyle(Quiet()).accessibilityLabel(tab.atHome ? browser.isPrivate ? "Search or type a site, private" : "Search or type a site" : "Address, \(shown)")
                .contextMenu {
                    if let u = tab.url, !tab.atHome { Button("Copy link") { UIPasteboard.general.url = u; browser.tell("Copied") }; Button("Share") { browser.sharing = Shared(url: u) } }
                    if UIPasteboard.general.hasStrings || UIPasteboard.general.hasURLs { Button("Paste and go") { if let s = UIPasteboard.general.string ?? UIPasteboard.general.url?.absoluteString { browser.go(s) } } }
                }
                .overlay(alignment: .leading) { if !small { Button { Feel.touch(0.4); browser.panel = .menu } label: { Icon("menu").foregroundStyle(Look.mid).frame(width: 52, height: high).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Menu") } }
                .overlay(alignment: .trailing) {
                    if !small, !tab.atHome || tab.leaving {
                        Button { Feel.touch(0.4); if tab.loading { tab.stop() } else { withAnimation(.smooth(duration: 0.6)) { turned += 360 }; tab.reload() } } label: {
                            ZStack { if tab.loading { Icon("x", 20).transition(.blurReplace) } else { Icon("reload", 20).rotationEffect(.degrees(Motion.calm ? 0 : turned)).transition(.blurReplace) } }
                                .animation(Motion.quick, value: tab.loading).foregroundStyle(Look.mid).frame(width: 52, height: high).contentShape(.rect)
                        }.buttonStyle(Quiet()).accessibilityLabel(tab.loading ? "Stop" : "Reload")
                    }
                }
                .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.2).delay(0.1)), removal: .opacity.animation(.easeOut(duration: 0.1))))
            }
            // One label for both: it glides from the middle to where you type.
            if browser.typing ? text.isEmpty : tab.atHome && !tab.leaving {
                VStack(spacing: 0) {
                    Text("Search or type a site").inter(17, 400, Look.dim).lineLimit(1).minimumScaleFactor(0.6)
                    if !browser.typing, let c = caption { Text(c).inter(12, 400, Look.dim).transition(.opacity.animation(Motion.quick)) }
                }
                    .padding(.horizontal, browser.typing ? 24 : 48)
                    .frame(maxWidth: .infinity, alignment: browser.typing ? .leading : .center).allowsHitTesting(false).accessibilityHidden(true)
                    .transition(.asymmetric(insertion: .opacity.animation(Motion.quick), removal: .identity))
            }
        }
        // The field fills up while a page loads, on phones without an island.
        .background(alignment: .leading) { GeometryReader { g in Rectangle().fill(.white.opacity(tab.loading && !browser.typing && Island.place(stage.size, stage.safe.top) == nil ? 0.11 : 0)).frame(width: g.size.width * tab.progress).animation(.smooth(duration: 0.5), value: tab.progress).animation(.easeOut(duration: 0.35), value: tab.loading) }.clipShape(.capsule) }
        .frame(height: high)
        .highPriorityGesture(DragGesture(minimumDistance: 10, coordinateSpace: .global).onChanged { stage.drag($0, browser) }.onEnded { stage.drop($0, browser) }, isEnabled: !browser.typing)
    }

    private var shown: String {
        if tab.atHome, !tab.leaving { return "Search or type a site" }
        return tab.url.flatMap(Address.words) ?? tab.host
    }
    private var caption: String? {
        let open = !tab.atHome && !tab.secure
        return browser.isPrivate ? open ? "Private, not secure" : "Private" : open ? "Not secure" : nil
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
        Feel.touch(); on = false
        withAnimation(Motion.move) { if rest != nil, let s = list.first { browser.go(s.url) } else { browser.go(text); browser.typing = false } }
    }

    // MARK: Answers

    /// The best one is closest to your thumb.
    @ViewBuilder private func answers(_ list: [Suggestion]) -> some View {
        VStack(spacing: 0) {
            if list.isEmpty {
                if !tab.atHome || touched { Flow(space: 28) { ForEach(browser.prefs.favorites) { f in Button { Feel.touch(); withAnimation(Motion.move) { browser.go(f.url) } } label: { Text(f.title).inter(17, 510, Look.mid).frame(height: 46) }.buttonStyle(Quiet()) } }.padding(.bottom, 8).transition(.opacity) }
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
    private func detail(_ s: Suggestion) -> String? { switch s.kind { case .tab: "Open tab"; case .history: "History"; default: nil } }
    private func pickOne(_ s: Suggestion) {
        Feel.touch(); on = false
        withAnimation(Motion.move) { if case .tab(let id) = s.kind, let t = browser.others(browser.isPrivate).first(where: { $0.id == id }) { browser.typing = false; browser.select(t) } else { browser.go(s.url) } }
    }
}
