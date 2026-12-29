import SwiftUI

/// The first start: you build your galaxy. It lies there without light. The search engine lights the middle, what you learn about the bar
/// lights the arms, blocking sweeps the junk out of it, the lock is a ring around it, and in the end you give it its colors.
/// Between the steps you fly, exactly as fast and as far as your finger goes.
struct Intro: View {
    @Bindable var browser: Browser
    let stage: Stage
    enum Step { case hello, engine, bar, block, lock, look, name }
    /// How far you have flown: 0 is the first step, 1 the next, and everything in between is on the way.
    @State private var x: CGFloat = 0
    @State private var unlocked = false
    @State private var wind = Wind()
    /// The galaxy goes on the home screen of the phone as well.
    @State private var worn = false
    private let steps: [Step] = [.hello, .engine, .bar, .block] + (Lock.possible ? [.lock] : []) + [.look] + Self.names
    /// The last step is a name of your own. Only if this Aphelion has names.
    private static var names: [Step] {
        #if HANDLES
        [.name]
        #else
        []
        #endif
    }
    /// The step you left from, so the page stays as it was while it fades away.
    @State private var last = 0
    private var at: Int { stage.intro ?? last }
    private var step: Step { steps[min(max(at, 0), steps.count - 1)] }
    private var asking: Bool { at > 0 }

    var body: some View {
        GeometryReader { g in
            let b = Spot(g.size, g.safeAreaInsets, .hello)
            ZStack(alignment: .topLeading) {
                // The swipe is on what lies behind and on the page, not around everything: then VoiceOver takes a lone button for the whole screen.
                Color.clear.contentShape(.rect).onTapGesture { if at < 0 { show(0) } }.gesture(swipe(g.size.width), isEnabled: at >= 0).accessibilityHidden(true)
                if at >= 0 { ForEach(max(0, at - 1)...min(steps.count - 1, at + 1), id: \.self) { i in
                    let p = Spot(g.size, g.safeAreaInsets, steps[i])
                    // In the last step the galaxy itself is what you swipe.
                    if steps[i] == .look, i == at { Color.clear.contentShape(.rect).frame(width: p.wide ? p.text.minX : g.size.width, height: p.wide ? g.size.height : p.text.minY - 52).modifier(Paint(browser: browser, galaxy: stage.galaxy, top: g.safeAreaInsets.top + 48, left: g.safeAreaInsets.leading)).padding(.top, 48).accessibilityHidden(true) }
                    Page(browser: browser, step: steps[i], here: i == at, away: Motion.calm ? CGFloat(at - i) : x - CGFloat(i), wide: p.wide, high: p.text.height, worn: $worn, stage: stage, act: act)
                        .frame(width: p.text.width, height: p.text.height, alignment: .top).gesture(swipe(g.size.width), isEnabled: i == at)
                        .offset(x: p.text.minX, y: p.text.minY).allowsHitTesting(i == at).veiled(i != at)
                } }
                // Laid out, not moved there: VoiceOver and Voice Control press where the layout says.
                VStack(alignment: .leading, spacing: 0) {
                    Spacer().frame(height: b.button.minY + (at < 0 && !Motion.calm ? 16 : 0))
                    button.frame(width: b.button.width, height: b.button.height).allowsHitTesting(at >= 0).veiled(at < 0).opacity(at < 0 ? 0 : 1).padding(.leading, b.button.minX)
                }
                .animation(Motion.slow.delay(0.22), value: at < 0)
                head.frame(width: b.head.width).padding(.leading, b.head.minX).allowsHitTesting(asking).veiled(!asking).opacity(asking ? 1 : 0).animation(Motion.move, value: asking)
            }
            .frame(width: g.size.width, height: g.size.height)
            .background { Follow(x: x) { [stage, wind] in if stage.galaxy.route != nil { stage.galaxy.along = Double($0) }; wind.blow($0) } }
            .onChange(of: stage.opened, initial: true) { if stage.opened, at < 0 { begin() } }
            .onChange(of: stage.intro, initial: true) { if let i = stage.intro { last = i } }
            .onChange(of: at) { arrive() }
            .onChange(of: stage.size) { if stage.galaxy.route != nil { route() } }
        }
        .onAppear { stage.sparks.landed = { [stage] p in stage.galaxy.build?.spots[p] = 1; stage.galaxy.ring(0.45); Feel.touch(0.9) } }
    }

    // MARK: Around the page

    /// Back, how far you are, and a way past the question.
    private var head: some View {
        HStack {
            Button { show(at - 1) } label: { Icon("back", 24).foregroundStyle(Look.mid).frame(width: 64, height: 44, alignment: .leading).contentShape(.rect) }.accessibilityLabel("Back")
            Spacer()
            HStack(spacing: 9) { ForEach(1..<steps.count, id: \.self) { i in Circle().fill(Look.text).frame(width: 6, height: 6).modifier(Near(x: x - CGFloat(i))) } }
                .accessibilityElement().accessibilityLabel("Step \(at) of \(steps.count - 1)")
            Spacer()
            let last = at == steps.count - 1, no = last && step == .look
            Button { if last { finish() } else { show(at + 1) } } label: { Text(last ? "Not now" : "Skip").inter(17, 400, Look.mid).fixedSize().frame(width: 64, height: 44, alignment: .trailing).contentShape(.rect) }.opacity(no ? 0 : 1).disabled(no).accessibilityHidden(no)
        }
        .buttonStyle(Quiet()).padding(.top, 4)
    }

    private var button: some View {
        Button(action: press) { ZStack { Text(label).id(label).transition(Motion.calm ? AnyTransition.opacity : AnyTransition(.blurReplace)) }.frame(maxWidth: .infinity) }
            .buttonStyle(MainButton(wide: true)).animation(Motion.quick, value: label)
    }
    #if HANDLES
    fileprivate static let own = (title: "A name of your own", text: "Like @nova, with a page on the web.\nEverything works without one, too.", button: "Choose a name")
    #else
    fileprivate static let own = (title: "", text: "", button: "")
    #endif
    private var label: String { switch step { case .hello: "Get started"; case .engine, .bar, .block: "Continue"; case .lock: "Use \(Lock.name)"; case .look: steps.last == .look ? "Start browsing" : "Continue"; case .name: Intro.own.button } }

    // MARK: Flying

    /// The logo has begun to pour out. The words come when the stars are in their places.
    private func begin() {
        Feel.pour(slow: true)
        Task { try? await Task.sleep(for: .seconds(Motion.calm ? 0.3 : 1.7)); if at < 0 { show(0) } }
    }
    private func route() { let s = stage.seats, all = steps.map { switch $0 { case .hello: s.hello; case .engine: s.engine; case .bar: s.arms; case .block: s.guarded; case .lock: s.lock; case .look: s.look; case .name: s.name } }; stage.galaxy.route = { Seats.way(all, $0) } }
    private func press() {
        switch step {
        case .lock:
            Task {
                guard await Lock.ask("Lock your private tabs") else { return }
                browser.prefs.lock = true; unlocked = true
                if !Motion.calm { stage.sparks.close(); Feel.close(); try? await Task.sleep(for: .seconds(0.86)); stage.galaxy.ring(1); try? await Task.sleep(for: .seconds(0.75)) } else { Feel.done() }
                if step == .lock { show(at + 1) }
            }
        case .look where steps.last == .look: finish()
        case .name:
            #if HANDLES
            stage.ending = { finish() }; withAnimation(Motion.slow) { browser.naming = .choose }
            #endif
        default: show(at + 1)
        }
    }
    /// Home, with everything you chose.
    private func finish() {
        let g = stage.galaxy, icon = worn
        #if HANDLES
        stage.ending = nil
        #endif
        Feel.arrive(); g.route = nil; g.speed = 2.3; g.goal = stage.seats.home; g.ring(1.2); stage.sparks.light = 0
        stage.barred = true; stage.arriving = true; browser.prefs.introduced = true; browser.prefs.news = NewsPanel.now; withAnimation(Motion.quick) { stage.intro = nil }
        Task { try? await Task.sleep(for: .seconds(1.6)); stage.arriving = false; g.build = nil; g.speed = 3.2; stage.sparks.clear(); if icon { Wardrobe.shared.wear(.galaxy, browser.prefs.tone) } }
    }
    private func swipe(_ w: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 14, coordinateSpace: .global)
            .onChanged { v in
                guard abs(v.translation.width) > abs(v.translation.height) || x != CGFloat(at), !Motion.calm else { return }
                stage.galaxy.speed = 9; let far = -v.translation.width / w * 0.92, open = far > 0 ? at < steps.count - 1 : at > 0
                x = CGFloat(at) + (open ? min(1, max(-1, far)) : far / 4)
            }
            .onEnded { v in
                let far = v.translation.width + (v.predictedEndTranslation.width - v.translation.width) * 0.45, next = at + (far < 0 ? 1 : -1)
                if abs(far) > w * 0.30, abs(v.translation.width) > abs(v.translation.height), steps.indices.contains(next) { show(next, thrown: true) } else { withAnimation(.smooth(duration: 0.6)) { x = CGFloat(at) } }
            }
    }
    private func show(_ i: Int, thrown: Bool = false) {
        guard steps.indices.contains(i) else { return }
        if at >= 0, !thrown { Feel.touch(0.7) }
        withAnimation(Motion.move) { stage.intro = i }
    }
    /// You are on your way to a step. Its light comes on when you are nearly there.
    private func arrive() {
        guard stage.intro != nil, at >= 0 else { return }
        let g = stage.galaxy, here = step
        if g.route == nil { x = CGFloat(at); g.along = Double(at); route(); if g.speed > 3 { g.speed = 3 } } else if !Motion.calm { g.speed = 9 }
        withAnimation(Motion.calm ? nil : .smooth(duration: 1.05)) { x = CGFloat(at) }
        guard let b = g.build else { return }
        stage.sparks.light = here == .hello || here == .engine ? 0.35 : 1; b.all = here == .look || here == .name ? 1 : 0
        if here == .hello { b.core = 0 }
        // What you skipped comes on by itself.
        if at > steps.firstIndex(of: .bar)! { for n in 0..<Self.arms { light(n, from: nil) } }
        stage.sparks.dirty = here == .block ? 1 : 0
        Task {
            try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 560)); guard step == here, stage.intro != nil else { return }
            switch here {
            case .engine: if b.core < 0.6 { b.core = 0.6; g.ring(0.5) }
            case .bar: b.core = 1
            case .block: b.core = 1; try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 500)); if step == here { sweep() }
            case .lock: b.core = 1
            case .look: stage.barred = true; b.core = 1; b.flash(0.7); g.ring(1.4); if !Motion.calm { Feel.burst() }
            case .name: stage.barred = true; b.core = 1; g.ring(0.8)
            default: break
            }
        }
    }
    /// How many stars the arms get while you try the bar.
    private static let arms = 11
    private func light(_ n: Int, from p: CGPoint?, wait: Double = 0) {
        guard !stage.sparks.has("\(n)") else { return }
        if Motion.calm || p == nil { stage.galaxy.build?.spots[stage.sparks.place(n)] = 1; if p == nil { return } }
        if !Motion.calm, let p { stage.sparks.add("\(n)", n, from: p, wait: wait) }
    }
    /// The wave takes the junk along. Strict leaves nothing.
    private func sweep() { stage.sparks.sweep(browser.prefs.strict ? 1 : 0.8); stage.galaxy.ring(browser.prefs.strict ? 1.5 : 1); Feel.sweep(browser.prefs.strict) }
    /// You did something, and the galaxy answers.
    private func act(_ a: Act) {
        let g = stage.galaxy
        switch a {
        case .engine: g.build?.core = 1; g.build?.flash(0.55); g.ring(0.9); Feel.light()
        case .swiped(let n, let p): for (k, i) in (n == 0 ? 0..<5 : 5..<Self.arms).enumerated() { light(i, from: p, wait: Double(k) * 0.07) }; g.ring(0.4)
        case .block: sweep()
        }
    }
    enum Act { case engine, swiped(Int, CGPoint), block }

    /// Where everything is on a step, inside the safe area.
    struct Spot {
        let text: CGRect, button: CGRect, head: CGRect, wide: Bool
        init(_ s: CGSize, _ safe: EdgeInsets, _ step: Step) {
            wide = s.width > s.height * 1.15
            let low = s.height - 12, tall: CGFloat = 56, full = s.height + safe.top + safe.bottom
            if wide {
                let w = min(400, s.width * 0.5), x = s.width * 0.73 - w / 2
                button = CGRect(x: x, y: low - tall, width: w, height: tall); let y = step == .hello || step == .lock || step == .name ? s.height * 0.24 : 52; text = CGRect(x: x, y: y, width: w, height: low - tall - 8 - y); head = CGRect(x: x, y: 0, width: w, height: 44)
            } else {
                let w = min(Look.column, s.width - 48), b = min(400, s.width - 48), part: CGFloat = switch step { case .hello: 0.555; case .engine: full < 700 ? 0.285 : 0.330; case .bar: full < 700 ? 0.300 : 0.372; case .block: full < 700 ? 0.430 : 0.505; case .lock: 0.555; case .look: full < 700 ? 0.420 : 0.520; case .name: 0.555 }
                button = CGRect(x: (s.width - b) / 2, y: low - tall, width: b, height: tall); let y = max(56, full * part - safe.top)
                text = CGRect(x: (s.width - w) / 2, y: y, width: w, height: button.minY - y - 12); head = CGRect(x: text.minX, y: 0, width: w, height: 44)
            }
        }
    }
}

/// Tells the galaxy, in every single frame, how far you have flown. So the words and the stars always move as one.
private struct Follow: View, Animatable {
    var x: CGFloat
    let go: (CGFloat) -> Void
    var animatableData: CGFloat { get { x } set { x = newValue } }
    var body: some View { let _ = go(x); Color.clear.accessibilityHidden(true) }
}
/// The dot of the step you are on is large, and the change runs along with your finger.
private struct Near: ViewModifier, Animatable {
    var x: CGFloat
    var animatableData: CGFloat { get { x } set { x = newValue } }
    func body(content: Content) -> some View { let k = max(0, 1 - abs(x)); content.scaleEffect(1 + 0.35 * k).opacity(x > 0 ? 0.55 + 0.45 * k : 0.25 + 0.75 * k) }
}
/// A line of the page while you fly: the farther down it stands, the longer its way. Old words are gone before new ones come.
private struct Drift: ViewModifier, Animatable {
    var away: CGFloat
    let turn: Int
    var animatableData: CGFloat { get { away } set { away = newValue } }
    func body(content: Content) -> some View {
        let calm = Motion.calm, a = abs(away), n = CGFloat(min(turn, 9)), t = min(1, max(0, (a - 0.02) / (0.44 - n * 0.018))), gone = t * t * (3 - 2 * t)
        content.opacity(1 - gone).blur(radius: turn < 2 && !calm && a < 0.6 ? gone * 9 : 0).offset(x: calm ? 0 : -away * (170 + n * 30)).scaleEffect(calm ? 1 : 1 - 0.06 * gone)
    }
}

/// You feel how fast you fly, and where you land.
private final class Wind {
    private var was: CGFloat = 0, when = 0.0, power = 0.0, flying = false
    func blow(_ x: CGFloat) {
        let now = CACurrentMediaTime(), dt = now - when; guard x != was else { return }
        if dt > 0.001 { power += (min(1, abs(Double(x - was)) / dt / 2.0) - power) * min(1, dt * 14) }
        if dt < 0.2 { Feel.wind(power * 0.7) }
        let whole = x.rounded(), off = abs(x - whole); if off > 0.2 { flying = true } else if off < 0.012, flying { flying = false; Feel.touch(0.85) }
        was = x; when = now
    }
}

/// One step: a title, a line about it, and what you do there.
private struct Page: View {
    @Bindable var browser: Browser
    let step: Intro.Step, here: Bool, away: CGFloat, wide: Bool, high: CGFloat
    @Binding var worn: Bool
    let stage: Stage, act: (Intro.Act) -> Void
    /// The very first words come by themselves. The others fly in.
    @State private var come = false
    @Namespace private var spot
    @ScaledMetric(relativeTo: .body) private var grow: CGFloat = 1

    var body: some View {
        // Cut off above and below, but not on the sides, where the words fly in from.
        ViewThatFits(in: .vertical) { all; ScrollView { all }.scrollIndicators(.hidden).scrollClipDisabled().mask { Rectangle().padding(.horizontal, -400) } }.task { come = true }
    }
    private var all: some View {
        VStack(spacing: 0) {
            Text(title).inter(step == .hello ? 34 : 28, 590).multilineTextAlignment(.center).lineLimit(1).minimumScaleFactor(0.6).accessibilityAddTraits(.isHeader).modifier(drift(0))
            Text(words).inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(4).fixedSize(horizontal: false, vertical: true).padding(.top, 10).modifier(drift(1))
            choices.padding(.top, wide ? 12 : min(28, high * 0.06))
        }
        .frame(maxWidth: .infinity)
    }
    private func drift(_ i: Int) -> some ViewModifier { Drift(away: away, turn: i).concat(Arrive(here: come || step != .hello, turn: i * 3, from: 0)) }

    @ViewBuilder private var choices: some View {
        switch step {
        case .engine:
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: wide ? 2 : 1), spacing: 2) {
                ForEach(Array(Engine.all.enumerated()), id: \.element.id) { i, e in
                    let on = browser.prefs.engine == e.name
                    Button { withAnimation(Motion.quick) { browser.prefs.engine = e.name }; act(.engine) } label: {
                        Text(e.name).inter(17, on ? 560 : 400, on ? Look.text : Look.faint).frame(maxWidth: .infinity).frame(height: 48 * grow)
                            .background { if on { Capsule().fill(Look.raised).matchedGeometryEffect(id: "on", in: spot) } }.contentShape(.capsule)
                    }
                    .buttonStyle(Quiet()).accessibilityAddTraits(on ? .isSelected : []).modifier(drift(2 + i))
                }
            }
            .frame(maxWidth: wide ? .infinity : 260)
        case .bar: TryBar(here: here, small: high < 390) { act(.swiped($0, $1)) }.modifier(drift(2))
        case .block:
            VStack(spacing: 4) {
                way("Standard", "Sites keep working as they should.", false).modifier(drift(2))
                way("Strict", "Also stops what the site itself puts in.\nNow and then a site breaks.", true).modifier(drift(3))
            }.frame(maxWidth: 380)
        case .look:
            VStack(spacing: wide || high < 300 ? 12 : 22) {
                Tones(browser: browser).modifier(drift(2))
                HStack(spacing: 18) { icon(.logo, false); icon(.galaxy, true) }.modifier(drift(3))
            }
        default: EmptyView()
        }
    }
    private func way(_ name: String, _ text: String, _ strict: Bool) -> some View {
        let on = browser.prefs.strict == strict
        return Button { withAnimation(Motion.quick) { browser.prefs.strict = strict }; act(.block) } label: {
            VStack(spacing: 3) { Text(name).inter(17, on ? 560 : 400, on ? Look.text : Look.faint); Text(text).inter(15, 400, on ? Look.mid : Look.dim).multilineTextAlignment(.center).lineSpacing(2).fixedSize(horizontal: false, vertical: true) }
                .padding(.horizontal, 20).padding(.vertical, 13).frame(maxWidth: .infinity)
                .background { if on { RoundedRectangle(cornerRadius: 26, style: .continuous).fill(Look.raised).matchedGeometryEffect(id: "way", in: spot) } }.contentShape(.rect(cornerRadius: 26))
        }.buttonStyle(Quiet()).accessibilityAddTraits(on ? .isSelected : [])
    }
    private func icon(_ f: AppIcon, _ galaxy: Bool) -> some View {
        let on = worn == galaxy, side: CGFloat = wide || high < 300 ? 52 : 62
        return Button { Feel.touch(0.6); withAnimation(Motion.quick) { worn = galaxy } } label: { AppIcon.Tile(face: f, tone: browser.prefs.tone, on: on, side: side, name: galaxy ? "Galaxy" : "Aphelion") }
            .buttonStyle(Quiet()).accessibilityLabel(galaxy ? "Galaxy as app icon" : "Logo as app icon").accessibilityAddTraits(on ? .isSelected : [])
    }
    private var title: String { switch step { case .hello: "Welcome to Aphelion"; case .engine: "Choose your search engine"; case .bar: "Try the bar"; case .block: "Block ads and trackers"; case .lock: "Lock private tabs"; case .look: "Choose your galaxy"; case .name: Intro.own.title } }
    private var words: String {
        switch step {
        case .hello: "A browser that blocks ads and trackers.\nSetting it up takes half a minute."
        case .engine: "It finds what you type in the bar."
        case .bar: "It’s how you get around."
        case .block: "How strict should Aphelion be?"
        case .lock: "\(Lock.name == "your passcode" ? "Your passcode" : Lock.name) opens your private tabs.\nNobody else can see them."
        case .look: "Swipe it, or pick a color. The icon follows."
        case .name: Intro.own.text
        }
    }
}
