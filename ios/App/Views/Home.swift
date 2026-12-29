import SwiftUI

/// The home screen: the galaxy, a greeting, and your favorites.
struct Home: View {
    let browser: Browser, stage: Stage, tab: Tab, size: CGSize
    @State private var words = Greeting.pick()
    @State private var editing: Favorite?
    @State private var adding = false
    @State private var counting = false
    /// How high everything under the galaxy is, and whether some of it is scrolled away.
    @State private var need: CGFloat = 0
    @State private var gone = false
    /// Where each favorite is, so its page can come out of it.
    private final class Spots { var at: [URL: CGRect] = [:] }
    @State private var spots = Spots()

    @State private var scrolled = ScrollPosition()
    var body: some View {
        let p = Place(size, stage.safe, need: need), here = !quiet && stage.intro == nil && stage.opened && tab.atHome, late = stage.arriving ? 0.42 : 0.06
        ZStack(alignment: .topLeading) {
            Look.bg
            SpaceView(galaxy: stage.galaxy, sparks: stage.sparks, running: tab.atHome && browser.panel != .look && !browser.speeding && !stage.settled && !(tab.isPrivate && browser.sealed)) { stage.first?() }
            if !tab.isPrivate {
                Color.clear.contentShape(.rect).frame(width: p.sky.width, height: p.sky.height)
                    .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .named("home")).onChanged { stage.galaxy.touch($0.location) }.onEnded { v in stage.galaxy.release(); if abs(v.translation.width) + abs(v.translation.height) < 8 { stage.galaxy.ring() } })
                    .position(x: p.sky.midX, y: p.sky.midY).allowsHitTesting(stage.intro == nil && !browser.typing).accessibilityHidden(true)
                let room = need > p.text.height + 1, cell = min(104, (p.text.width / 4).rounded(.down))
                ScrollView {
                    VStack(spacing: 26) {
                        if browser.prefs.greeting { ViewThatFits(in: .horizontal) {
                            Text(words).inter(30, 590).lineLimit(1)
                            Text(Greeting.two(words)).inter(30, 590).multilineTextAlignment(.center).minimumScaleFactor(0.7).lineLimit(2)
                        }.dynamicTypeSize(...DynamicTypeSize.xxLarge).modifier(Rise(here: here, turn: 0, late: late)) }
                        Flow(space: 0, line: 20) {
                            ForEach(Array(browser.prefs.favorites.enumerated()), id: \.element.id) { i, f in
                                Button { Feel.touch(); stage.origin = spots.at[f.id]; browser.go(f.url) } label: { SiteCell(favorite: f, width: cell) { [spots] in spots.at[f.id] = $0 } }.buttonStyle(Sink()).accessibilityLabel(f.title)
                                    .contextMenu { Button("Open in new tab") { browser.newTab(url: f.url, behind: true) }; Button("Edit") { editing = f }; Button("Remove", role: .destructive) { withAnimation(Motion.move) { browser.prefs.favorites.removeAll { $0.id == f.id } } } }
                                    .modifier(Rise(here: here, turn: i + 2, late: late)).transition(.opacity.combined(with: .scale(scale: 0.9)))
                            }
                            more(cell).modifier(Rise(here: here, turn: browser.prefs.favorites.count + 2, late: late))
                        }
                        if browser.prefs.numbers || browser.prefs.countdown != nil { Figures(browser: browser, counting: $counting).modifier(Rise(here: here, turn: browser.prefs.favorites.count + 4, late: late)).transition(.opacity) }
                    }
                    // Always as high as it wants to be. If it depended on the room there is, the two would go on changing each other without end.
                    .padding(.vertical, 6).frame(maxWidth: .infinity).fixedSize(horizontal: false, vertical: true)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height.rounded(.up) } action: { if abs($0 - need) > 1 { need = $0 } }
                    .frame(minHeight: p.text.height)
                }
                .scrollPosition($scrolled)
                // Added under a home screen that is already full: go there, so you see it come.
                .onChange(of: [browser.prefs.numbers, browser.prefs.countdown != nil]) { was, now in
                    guard zip(was, now).contains(where: { !$0 && $1 }) else { return }
                    Task { try? await Task.sleep(for: .seconds(0.3)); withAnimation(Motion.move) { scrolled.scrollTo(edge: .bottom) } }
                }
                .scrollIndicators(.hidden).scrollBounceBehavior(.basedOnSize).scrollClipDisabled(!room)
                .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y > 3 } action: { _, on in withAnimation(Motion.quick) { gone = on } }
                .mask { VStack(spacing: 0) { LinearGradient(colors: [.black.opacity(gone ? 0 : 1), .black], startPoint: .top, endPoint: .bottom).frame(height: 22); Color.black }.padding(.horizontal, -40).padding(.vertical, room ? 0 : -40) }
                .frame(width: p.text.width, height: p.text.height).position(x: p.text.midX, y: p.text.midY)
                .allowsHitTesting(here).veiled(!here)
            } else {
                PrivateHome(browser: browser).frame(width: size.width, height: size.height).opacity(quiet ? 0 : 1).animation(Motion.move, value: quiet)
            }
        }
        .coordinateSpace(.named("home"))
        .onChange(of: [size.width, size.height, quiet ? 1 : 0, browser.panel != nil ? 1 : 0, tab.leaving ? 1 : 0, CGFloat(stage.intro ?? 99), tab.isPrivate ? 1 : 0], initial: true) { place() }
        .onChange(of: tab.atHome) { if tab.atHome { words = Greeting.pick() } }
        .onChange(of: p.lift, initial: true) { stage.higher = p.lift; place() }
        .task(id: Asked(sites: browser.prefs.favorites.map(\.url), on: here && !tab.isPrivate && browser.prefs.introduced)) { if here, !tab.isPrivate, browser.prefs.introduced { await SiteIcons.shared.load(browser.prefs.favorites) } }
        .onChange(of: tab.id) { words = Greeting.pick() }
        // While you wait for a page, a ring of light runs out through it every now and then.
        .task(id: tab.leaving) { while tab.leaving, !Task.isCancelled { stage.galaxy.ring(0.8); try? await Task.sleep(for: .seconds(1.3)) } }
        .sheet(item: $editing) { FavoritePanel(browser: browser, old: $0) }
        .sheet(isPresented: $adding) { FavoritePanel(browser: browser, old: nil) }
        .sheet(isPresented: $counting) { CountdownPanel(browser: browser) }
    }
    private struct Asked: Equatable { let sites: [URL], on: Bool }

    /// The last one in the row: another favorite, or something to show under them.
    private func more(_ width: CGFloat) -> some View {
        let p = browser.prefs
        return Menu {
            Button("Favorite") { adding = true }
            if p.countdown == nil { Button("Countdown") { counting = true } }
            if !p.numbers { Button("Your numbers") { withAnimation(Motion.move) { p.numbers = true } } }
        } label: {
            VStack(spacing: 8) { Icon("plus", 22).foregroundStyle(Look.dim).frame(width: 58, height: 58); Text("Add").inter(13, 400, Look.dim).dynamicTypeSize(...DynamicTypeSize.accessibility1) }.frame(width: width).contentShape(.rect)
        }.buttonStyle(Quiet()).menuOrder(.fixed).accessibilityLabel("Add to the home screen")
    }

    private var quiet: Bool { browser.typing || tab.leaving }

    /// The galaxy steps back while you type, and comes closer while a page is on its way.
    private func place() {
        guard stage.intro == nil else { return }
        let sky = stage.galaxy, seats = stage.seats; sky.covered = browser.panel != nil
        sky.goal = tab.isPrivate ? seats.quiet : tab.leaving ? seats.leaving : browser.typing || browser.panel != nil ? seats.typing : seats.home
        if tab.isPrivate, browser.typing { sky.goal.stars = 0.12 }
    }
}

/// Where things are on the home screen, on any size.
struct Place {
    /// The galaxy that your finger can turn, and the words.
    let sky: CGRect, text: CGRect
    /// How much higher the words start than they would with little to show. Beyond that they scroll.
    var lift: CGFloat = 0
    init(_ s: CGSize, _ safe: EdgeInsets, need: CGFloat = 0) {
        let bottom = s.height - safe.bottom - 78
        if s.width > s.height * 1.15 {
            let w = min(420, s.width * 0.44); text = CGRect(x: s.width * 0.71 - w / 2, y: safe.top, width: w, height: bottom - safe.top)
            sky = CGRect(x: 0, y: 0, width: text.minX - 8, height: bottom)
        } else {
            let top = safe.top + 12, room = bottom - top
            let radius = min(s.width * 0.386, room * 0.235, 190), w = min(Look.column, s.width - 44), low = top + room * 0.045 + radius * 2 + 24
            lift = min(max(0, need - (bottom - low)), s.height * 0.17); let y = low - lift
            sky = CGRect(x: 0, y: safe.top, width: s.width, height: y - 6 - safe.top); text = CGRect(x: (s.width - w) / 2, y: y, width: w, height: min(max(260, need), bottom - y))
        }
    }
}

/// The same home screen, standing still. For the pictures of tabs.
struct HomePicture: View {
    let stage: Stage, isPrivate: Bool
    var body: some View {
        ZStack(alignment: .topLeading) { Look.bg; SkyPicture(stage: stage, isPrivate: isPrivate); if isPrivate { Text("Private tabs").inter(38, 590).position(x: stage.size.width / 2, y: stage.size.height * 0.42) } }.frame(width: stage.size.width, height: stage.size.height)
    }
}

/// The galaxy standing still, drawn once for each size of the screen.
struct SkyPicture: View {
    let stage: Stage, isPrivate: Bool
    var body: some View { if let i = Skies.shared.picture(stage, isPrivate) { Image(uiImage: i).resizable().frame(width: stage.size.width, height: stage.size.height).accessibilityHidden(true) } }
}

/// Pictures of the galaxy for the cards of empty tabs. They are drawn beforehand, in a quiet moment.
@Observable final class Skies {
    static let shared = Skies()
    private var kept: [String: UIImage] = [:]
    @ObservationIgnored private var asked: Set<String> = []
    private func key(_ s: Stage, _ p: Bool) -> String { "\(s.size) \(p) \(p ? "" : "\(Galaxy.tone.rawValue) \(Int(s.higher))")" }
    func picture(_ s: Stage, _ p: Bool) -> UIImage? {
        if let i = kept[key(s, p)] { return i }
        Task { await prepare(s, p) }
        // Until the new one is there: the other colors, or nothing.
        return kept.first { $0.key.hasPrefix("\(s.size) \(p) ") }?.value
    }
    func prepare(_ s: Stage, _ p: Bool) async {
        let k = key(s, p); guard s.size.width > 0, kept[k] == nil, asked.insert(k).inserted else { return }; defer { asked.remove(k) }
        guard let i = await SpaceView.Chip.picture(p ? s.seats.quiet : s.seats.home, s.size, scale: 2) else { return }
        if kept.count > 3 { kept = [:] }; kept[k] = i
    }
}

struct PrivateHome: View {
    @Bindable var browser: Browser
    var body: some View {
        VStack(spacing: 12) {
            Text("Private tabs").inter(38, 590)
            Text("History and logins are not saved.\nEverything is deleted when you close them.").inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
            VStack(spacing: 14) {
                TorSwitch(browser: browser)
                if Lock.possible { LockSwitch(browser: browser, title: "Lock with \(Lock.name)") }
            }.padding(.top, 34)
        }
        .padding(.horizontal, 32).frame(maxWidth: Look.column).padding(.bottom, 60)
    }
}

/// Off until you want it. Other private tabs close first, so what you did before can't be linked to what you do through Tor.
struct TorSwitch: View {
    let browser: Browser
    @State private var wanted: Bool?
    var body: some View {
        let o = Onion.shared, on = browser.prefs.tor
        Toggle(isOn: Binding { on } set: { if browser.others { wanted = $0 } else { turn($0) } }) {
            Text("Use Tor").inter(17)
            Text(on ? o.words : "Hides your IP address. Pages load slower.").inter(15, 400, Look.dim).lineLimit(3).fixedSize(horizontal: false, vertical: true).contentTransition(.opacity)
        }.tint(Look.accent).frame(minHeight: 52).sensoryFeedback(.selection, trigger: on)
            .confirmationDialog(wanted == true ? "Use Tor?" : "Turn off Tor?", isPresented: Binding { wanted != nil } set: { if !$0 { wanted = nil } }, titleVisibility: .visible, presenting: wanted) { w in
                Button(w ? "Close them and use Tor" : "Close them and turn off Tor", role: .destructive) { turn(w) }
            } message: { _ in Text("Your open private tabs are closed first, so nobody can link them together.") }
            .onAppear { browser.ready() }
    }
    private func turn(_ on: Bool) { withAnimation(Motion.quick) { browser.use(tor: on) } }
}

/// Turning the lock on or off asks who you are first.
struct LockSwitch: View {
    let browser: Browser, title: String
    @State private var busy = false
    var body: some View {
        let p = browser.prefs
        Toggle(isOn: Binding { p.lock } set: { on in
            guard !busy else { return }; busy = true
            Task {
                if await Lock.ask(on ? "Lock your private tabs" : "Turn off the lock") { if on { browser.lock.passed() }; withAnimation(Motion.quick) { p.lock = on }; if on, !browser.isPrivate { browser.lock.close() } } else { Feel.no() }
                busy = false
            }
        }) {
            Text(title).inter(17)
            Text("Asked for every time you open them.").inter(15, 400, Look.dim).lineLimit(3).fixedSize(horizontal: false, vertical: true)
        }.tint(Look.accent).frame(minHeight: 52)
    }
}

enum Greeting {
    /// Two lines: one sentence each, or a break as close to the middle as there is a space.
    static func two(_ s: String) -> String {
        if let r = s.range(of: ". ") { return s.replacingCharacters(in: r, with: ".\n") }
        let half = s.count / 2, spaces = s.indices.filter { s[$0] == " " }
        guard let i = spaces.min(by: { abs(s.distance(from: s.startIndex, to: $0) - half) < abs(s.distance(from: s.startIndex, to: $1) - half) }) else { return s }
        return s.replacingCharacters(in: i...i, with: "\n")
    }
    /// The only place where Aphelion jokes.
    static func all(_ d: Date) -> [String] {
        let h = Calendar.current.component(.hour, from: d), day = Calendar.current.component(.weekday, from: d)
        var s = h < 5 ? ["Still up? Same.", "The internet is quieter now.", "One more tab, then bed.", "Nobody else is awake. Enjoy it."]
            : h < 10 ? ["Coffee first. Tabs second.", "You’re early. Or very late.", "Fresh day, zero tabs. For now.", "Morning. Let’s not open 40 tabs."]
            : h < 14 ? ["Back again. Good taste.", "What are we looking up?", "Just one tab. Sure.", "Ask away. Nobody’s listening."]
            : h < 18 ? ["Almost done for today. Almost.", "Quick search or rabbit hole?", "This is a judgment-free tab.", "You had a reason to open this."]
            : ["Evening. Nobody’s watching.", "Long day? Short searches.", "The good part of the day.", "Nothing here wants your email."]
        if day == 6 && h > 14 { s.append("It’s Friday. Close the work tabs.") }
        if day == 2 && h < 12 { s.append("Monday. We’ll get through it.") }
        if day == 1 { s.append("Sunday tabs are the best tabs.") }
        return s
    }
    /// The hyphen keeps its word on one line.
    static func pick() -> String { all(.now).randomElement()!.replacingOccurrences(of: "-", with: "\u{2011}") }
}

/// Words side by side in the middle, on as many lines as they need.
struct Flow: Layout {
    var space: CGFloat = 28, line: CGFloat = 0
    private func lines(_ w: CGFloat, _ v: Subviews) -> [(items: [(Int, CGSize)], width: CGFloat, height: CGFloat)] {
        var out: [(items: [(Int, CGSize)], width: CGFloat, height: CGFloat)] = []
        for i in v.indices {
            let s = v[i].sizeThatFits(ProposedViewSize(width: w, height: nil))
            if let l = out.last, l.width + space + s.width <= w { out[out.count - 1].items.append((i, s)); out[out.count - 1].width += space + s.width; out[out.count - 1].height = max(l.height, s.height) } else { out.append(([(i, s)], s.width, s.height)) }
        }
        return out
    }
    func sizeThatFits(proposal p: ProposedViewSize, subviews v: Subviews, cache: inout ()) -> CGSize {
        let w = p.width ?? 360, l = lines(w, v); return CGSize(width: w, height: l.map(\.height).reduce(0, +) + line * CGFloat(max(0, l.count - 1)))
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews v: Subviews, cache: inout ()) {
        var y = b.minY
        for l in lines(b.width, v) { var x = b.midX - l.width / 2; for (i, s) in l.items { v[i].place(at: CGPoint(x: x, y: y + (l.height - s.height) / 2), proposal: ProposedViewSize(s)); x += s.width + space }; y += l.height + line }
    }
}

struct FavoritePanel: View {
    let browser: Browser, old: Favorite?
    @State private var address = ""
    @State private var name = ""
    @FocusState private var on: Bool
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        VStack(spacing: 14) {
            Text(old == nil ? "Add a favorite" : "Edit favorite").inter(22, 590).padding(.bottom, 8)
            TextField("", text: $address, prompt: Text("Address, like spotify.com").foregroundStyle(Look.dim)).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled().focused($on).submitLabel(.next).box()
            TextField("", text: $name, prompt: Text("Name").foregroundStyle(Look.dim)).submitLabel(.done).onSubmit(save).box()
            Button("Save", action: save).buttonStyle(MainButton()).disabled(Address.site(address) == nil).opacity(Address.site(address) == nil ? 0.4 : 1).padding(.top, 10)
        }
        .padding(.horizontal, 26).padding(.top, 30).frame(maxWidth: Look.column).frame(maxHeight: .infinity, alignment: .top)
        .presentationDetents([.height(320)]).presentationBackground(Look.card).preferredColorScheme(.dark)
        .onAppear { address = old?.url.absoluteString ?? ""; name = old?.title ?? ""; on = true }
    }
    private func save() {
        guard let u = Address.site(address) else { return }
        let f = Favorite(url: u, title: name.trimmingCharacters(in: .whitespaces).isEmpty ? Address.name(Address.host(u)) : name.trimmingCharacters(in: .whitespaces))
        withAnimation(Motion.move) { if let old, let i = browser.prefs.favorites.firstIndex(of: old) { browser.prefs.favorites[i] = f } else if !browser.prefs.isFavorite(u) { browser.prefs.favorites.append(f) } }
        Feel.touch(); dismiss()
    }
}
extension View { func box() -> some View { inter(17).padding(.horizontal, 18).frame(height: 52).background(Color(hex: 0x222326), in: .rect(cornerRadius: 16)) } }
