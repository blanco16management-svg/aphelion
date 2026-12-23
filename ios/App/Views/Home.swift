import SwiftUI

/// The home screen: the galaxy, a greeting, and your favorites.
struct Home: View {
    let browser: Browser, stage: Stage, tab: Tab, size: CGSize
    @State private var words = Greeting.pick()
    @State private var editing: Favorite?
    @State private var adding = false

    var body: some View {
        let p = Place(size, stage.safe), here = !quiet && stage.intro == nil && stage.opened && tab.atHome, late = stage.arriving ? 0.42 : 0.06
        ZStack(alignment: .topLeading) {
            Look.bg
            SpaceView(galaxy: stage.galaxy, sparks: stage.sparks, running: tab.atHome && !stage.settled && !(tab.isPrivate && browser.sealed)) { stage.first?() }
            if !tab.isPrivate {
                Color.clear.contentShape(.rect).frame(width: p.sky.width, height: p.sky.height)
                    .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .named("home")).onChanged { stage.galaxy.touch($0.location) }.onEnded { v in stage.galaxy.release(); if abs(v.translation.width) + abs(v.translation.height) < 8 { stage.galaxy.ring() } })
                    .position(x: p.sky.midX, y: p.sky.midY).allowsHitTesting(stage.intro == nil && !browser.typing).accessibilityHidden(true)
                VStack(spacing: 14) {
                    if browser.prefs.greeting { ViewThatFits(in: .horizontal) {
                        Text(words).inter(30, 590).lineLimit(1)
                        Text(Greeting.two(words)).inter(30, 590).multilineTextAlignment(.center).minimumScaleFactor(0.7).lineLimit(2)
                    }.dynamicTypeSize(...DynamicTypeSize.xxLarge).modifier(Rise(here: here, turn: 0, late: late)) }
                    Flow(space: 28) {
                        ForEach(Array(browser.prefs.favorites.enumerated()), id: \.element.id) { i, f in
                            Button { Feel.touch(); browser.go(f.url) } label: { Text(f.title).inter(17, 510, Look.mid).lineLimit(1).frame(height: 46) }.buttonStyle(Quiet())
                                .contextMenu { Button("Open in new tab") { browser.newTab(url: f.url, behind: true) }; Button("Edit") { editing = f }; Button("Remove", role: .destructive) { withAnimation(Motion.move) { browser.prefs.favorites.removeAll { $0.id == f.id } } } }
                                .modifier(Rise(here: here, turn: i + 2, late: late)).transition(.opacity.combined(with: .scale(scale: 0.9)))
                        }
                        Button { adding = true } label: { Text("Add").inter(17, 400, Look.faint).frame(height: 46) }.buttonStyle(Quiet()).accessibilityLabel("Add a favorite").modifier(Rise(here: here, turn: browser.prefs.favorites.count + 2, late: late))
                    }
                }
                .frame(width: p.text.width).position(x: p.text.midX, y: p.text.midY)
                .allowsHitTesting(here).accessibilityHidden(!here)
            } else {
                PrivateHome(browser: browser).frame(width: size.width, height: size.height).opacity(quiet ? 0 : 1).animation(Motion.move, value: quiet)
            }
        }
        .coordinateSpace(.named("home"))
        .onChange(of: [size.width, size.height, quiet ? 1 : 0, tab.leaving ? 1 : 0, CGFloat(stage.intro ?? 99), tab.isPrivate ? 1 : 0], initial: true) { place() }
        .onChange(of: tab.atHome) { if tab.atHome { words = Greeting.pick() } }
        .onChange(of: tab.id) { words = Greeting.pick() }
        // While you wait for a page, a ring of light runs out through it every now and then.
        .task(id: tab.leaving) { while tab.leaving, !Task.isCancelled { stage.galaxy.ring(0.8); try? await Task.sleep(for: .seconds(1.3)) } }
        .sheet(item: $editing) { FavoritePanel(browser: browser, old: $0) }
        .sheet(isPresented: $adding) { FavoritePanel(browser: browser, old: nil) }
    }

    private var quiet: Bool { browser.typing || tab.leaving }

    /// The galaxy steps back while you type, and comes closer while a page is on its way.
    private func place() {
        guard stage.intro == nil else { return }
        let sky = stage.galaxy, seats = stage.seats
        sky.goal = tab.isPrivate ? seats.quiet : tab.leaving ? seats.leaving : browser.typing ? seats.typing : seats.home
        if tab.isPrivate, browser.typing { sky.goal.stars = 0.12 }
    }
}

/// Where things are on the home screen, on any size.
struct Place {
    /// The galaxy that your finger can turn, and the words.
    let sky: CGRect, text: CGRect
    init(_ s: CGSize, _ safe: EdgeInsets) {
        let bottom = s.height - safe.bottom - 78
        if s.width > s.height * 1.15 {
            let w = min(420, s.width * 0.44); text = CGRect(x: s.width * 0.71 - w / 2, y: safe.top, width: w, height: bottom - safe.top)
            sky = CGRect(x: 0, y: 0, width: text.minX - 8, height: bottom)
        } else {
            let top = safe.top + 12, room = bottom - top
            let radius = min(s.width * 0.386, room * 0.235, 190), w = min(Look.column, s.width - 64), y = top + room * 0.045 + radius * 2 + 24
            sky = CGRect(x: 0, y: safe.top, width: s.width, height: y - 6 - safe.top); text = CGRect(x: (s.width - w) / 2, y: y, width: w, height: min(260, bottom - y))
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
    private static var kept: [String: UIImage] = [:]
    var body: some View { if let i = image { Image(uiImage: i).resizable().frame(width: stage.size.width, height: stage.size.height).accessibilityHidden(true) } }
    private var image: UIImage? {
        let k = "\(stage.size) \(isPrivate)"; if let i = Self.kept[k] { return i }
        guard stage.size.width > 0, let i = SpaceView.Chip.picture(isPrivate ? stage.seats.quiet : stage.seats.home, stage.size, scale: 2) else { return nil }
        if Self.kept.count > 3 { Self.kept = [:] }; Self.kept[k] = i; return i
    }
}

struct PrivateHome: View {
    @Bindable var browser: Browser
    var body: some View {
        VStack(spacing: 12) {
            Text("Private tabs").inter(38, 590)
            Text("History and logins are not saved.\nEverything is deleted when you close them.").inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
            if Lock.possible { LockSwitch(browser: browser, title: "Lock with \(Lock.name)").padding(.top, 34) }
        }
        .padding(.horizontal, 32).frame(maxWidth: Look.column).padding(.bottom, 60)
    }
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
            Text("Asked for every time you open them.").inter(15, 400, Look.dim)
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
