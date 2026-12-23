import SwiftUI

/// The first start: you build your galaxy. It lies there without light. The search engine lights the middle, every favorite is a star
/// that flies into an arm, and the lock is a ring around it. Between the steps you fly, exactly as fast and as far as your finger goes.
struct Intro: View {
    @Bindable var browser: Browser
    let stage: Stage
    enum Step { case hello, engine, favorites, lock, done }
    /// How far you have flown: 0 is the first step, 1 the next, and everything in between is on the way.
    @State private var x: CGFloat = 0
    @State private var unlocked = false
    @State private var wind = Wind()
    @State private var spots = Spots()
    private let steps: [Step] = [.hello, .engine, .favorites] + (Lock.possible ? [.lock] : []) + [.done]
    /// The step you left from, so the page stays as it was while it fades away.
    @State private var last = 0
    private var at: Int { stage.intro ?? last }
    private var step: Step { steps[min(max(at, 0), steps.count - 1)] }
    private var asking: Bool { at > 0 && at < steps.count - 1 }
    /// Where the buttons are on the screen. The stars start there.
    final class Spots { var at: [String: CGPoint] = [:] }

    var body: some View {
        GeometryReader { g in
            let b = Spot(g.size, g.safeAreaInsets, .hello)
            ZStack(alignment: .topLeading) {
                // The swipe is on what lies behind and on the page, not around everything: then VoiceOver takes a lone button for the whole screen.
                Color.clear.contentShape(.rect).onTapGesture { if at < 0 { show(0) } }.gesture(swipe(g.size.width), isEnabled: at >= 0).accessibilityHidden(true)
                if at >= 0 { ForEach(max(0, at - 1)...min(steps.count - 1, at + 1), id: \.self) { i in
                    let p = Spot(g.size, g.safeAreaInsets, steps[i])
                    Page(browser: browser, step: steps[i], here: i == at, away: Motion.calm ? CGFloat(at - i) : x - CGFloat(i), wide: p.wide, high: p.text.height, spots: spots, chose: chose)
                        .frame(width: p.text.width, height: p.text.height, alignment: .top).gesture(swipe(g.size.width), isEnabled: i == at)
                        .offset(x: p.text.minX, y: p.text.minY).allowsHitTesting(i == at).accessibilityHidden(i != at)
                } }
                // Laid out, not moved there: VoiceOver and Voice Control press where the layout says.
                VStack(alignment: .leading, spacing: 0) {
                    Spacer().frame(height: b.button.minY + (at < 0 && !Motion.calm ? 16 : 0))
                    button.frame(width: b.button.width, height: b.button.height).allowsHitTesting(at >= 0).accessibilityHidden(at < 0).opacity(at < 0 ? 0 : 1).padding(.leading, b.button.minX)
                }
                .animation(Motion.slow.delay(0.22), value: at < 0)
                head.frame(width: b.head.width).padding(.leading, b.head.minX).allowsHitTesting(asking).accessibilityHidden(!asking).opacity(asking ? 1 : 0).animation(Motion.move, value: asking)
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
            HStack(spacing: 9) { ForEach(1..<steps.count - 1, id: \.self) { i in Circle().fill(Look.text).frame(width: 6, height: 6).modifier(Near(x: x - CGFloat(i))) } }
                .accessibilityElement().accessibilityLabel("Step \(at) of \(steps.count - 2)")
            Spacer()
            Button { show(at + 1) } label: { Text("Skip").inter(17, 400, Look.mid).frame(width: 64, height: 44, alignment: .trailing).contentShape(.rect) }
        }
        .buttonStyle(Quiet()).padding(.top, 4)
    }

    private var button: some View {
        Button(action: press) { ZStack { Text(label).id(label).transition(Motion.calm ? AnyTransition.opacity : AnyTransition(.blurReplace)) }.frame(maxWidth: .infinity) }
            .buttonStyle(MainButton(wide: true)).animation(Motion.quick, value: label)
    }
    private var label: String { switch step { case .hello: "Get started"; case .engine, .favorites: "Continue"; case .lock: "Use \(Lock.name)"; case .done: "Start browsing" } }

    // MARK: Flying

    /// The logo has begun to pour out. The words come when the stars are in their places.
    private func begin() {
        Feel.pour(slow: true)
        Task { try? await Task.sleep(for: .seconds(Motion.calm ? 0.3 : 1.7)); if at < 0 { show(0) } }
    }
    private func route() { let s = stage.seats, all = steps.map { switch $0 { case .hello: s.hello; case .engine: s.engine; case .favorites: s.favorites; case .lock: s.lock; case .done: s.done } }; stage.galaxy.route = { Seats.way(all, $0) } }
    private func press() {
        switch step {
        case .lock:
            Task {
                guard await Lock.ask("Lock your private tabs") else { return }
                browser.prefs.lock = true; unlocked = true
                if !Motion.calm { stage.sparks.close(); Feel.close(); try? await Task.sleep(for: .seconds(0.86)); stage.galaxy.ring(1); try? await Task.sleep(for: .seconds(0.75)) } else { Feel.done() }
                if step == .lock { show(at + 1) }
            }
        case .done:
            let g = stage.galaxy
            Feel.arrive(); g.route = nil; g.speed = 2.3; g.goal = stage.seats.home; g.ring(1.2); stage.sparks.light = 0
            stage.barred = true; stage.arriving = true; browser.prefs.introduced = true; withAnimation(Motion.quick) { stage.intro = nil }
            Task { try? await Task.sleep(for: .seconds(1.6)); stage.arriving = false; g.build = nil; g.speed = 3.2; stage.sparks.clear() }
        default: show(at + 1)
        }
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
        withAnimation(Motion.calm ? nil : .smooth(duration: 1.15)) { x = CGFloat(at) }
        guard let b = g.build else { return }
        stage.sparks.light = here == .hello || here == .engine ? 0.35 : 1; b.all = here == .done ? 1 : 0
        if here == .hello { b.core = 0 }
        Task {
            try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 620)); guard step == here, stage.intro != nil else { return }
            switch here {
            case .engine: if b.core < 0.6 { b.core = 0.6; g.ring(0.5) }
            case .favorites: b.core = 1; try? await Task.sleep(for: .milliseconds(Motion.calm ? 0 : 280)); if step == here { gather() }
            case .lock: b.core = 1
            case .done: stage.barred = true; b.core = 1; b.flash(0.7); g.ring(1.4); if !Motion.calm { Feel.burst() }
            default: break
            }
        }
    }
    /// The favorites you already have fly in one after another.
    private func gather() {
        var wait = 0.0
        for (n, f) in Prefs.known.enumerated() where browser.prefs.isFavorite(f.url) && !stage.sparks.has(f.title) { fly(f, n, wait); wait += 0.11 }
    }
    private func fly(_ f: Favorite, _ n: Int, _ wait: Double = 0) {
        if Motion.calm { stage.galaxy.build?.spots[stage.sparks.place(n)] = 1; return }
        stage.sparks.add(f.title, n, from: spots.at[f.title] ?? CGPoint(x: stage.size.width / 2, y: stage.size.height), wait: wait)
    }
    /// You chose something, and the galaxy answers.
    private func chose(_ f: Favorite?) {
        let g = stage.galaxy
        guard let f, let n = Prefs.known.firstIndex(of: f) else { g.build?.core = 1; g.build?.flash(0.55); g.ring(0.9); Feel.light(); return }
        if browser.prefs.isFavorite(f.url) { Feel.star(browser.prefs.favorites.count); fly(f, n) } else { Feel.step(); stage.sparks.remove(f.title); g.build?.spots[stage.sparks.place(n)] = nil }
    }

    /// Where everything is on a step, inside the safe area.
    struct Spot {
        let text: CGRect, button: CGRect, head: CGRect, wide: Bool
        init(_ s: CGSize, _ safe: EdgeInsets, _ step: Step) {
            wide = s.width > s.height * 1.15
            let low = s.height - 12, tall: CGFloat = 56, full = s.height + safe.top + safe.bottom
            if wide {
                let w = min(400, s.width * 0.5), x = s.width * 0.73 - w / 2
                button = CGRect(x: x, y: low - tall, width: w, height: tall); let y = step == .hello || step == .lock ? s.height * 0.24 : 52; text = CGRect(x: x, y: y, width: w, height: low - tall - 8 - y); head = CGRect(x: x, y: 0, width: w, height: 44)
            } else {
                let w = min(Look.column, s.width - 48), b = min(400, s.width - 48), part: CGFloat = switch step { case .hello: 0.555; case .engine: full < 700 ? 0.285 : 0.330; case .favorites: full < 700 ? 0.350 : 0.385; case .lock: 0.555; case .done: 0.375 }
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

/// One step: a title, a line about it, and what you choose from.
private struct Page: View {
    @Bindable var browser: Browser
    let step: Intro.Step, here: Bool, away: CGFloat, wide: Bool, high: CGFloat, spots: Intro.Spots, chose: (Favorite?) -> Void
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
                    Button { withAnimation(Motion.quick) { browser.prefs.engine = e.name }; chose(nil) } label: {
                        Text(e.name).inter(17, on ? 560 : 400, on ? Look.text : Look.faint).frame(maxWidth: .infinity).frame(height: 48 * grow)
                            .background { if on { Capsule().fill(Look.raised).matchedGeometryEffect(id: "on", in: spot) } }.contentShape(.capsule)
                    }
                    .buttonStyle(Quiet()).accessibilityAddTraits(on ? .isSelected : []).modifier(drift(2 + i))
                }
            }
            .frame(maxWidth: wide ? .infinity : 260)
        case .favorites:
            Flow(space: 4, line: wide ? 1 : 6) {
                ForEach(Array(Prefs.known.enumerated()), id: \.element.id) { i, f in
                    let on = browser.prefs.isFavorite(f.url)
                    Button { withAnimation(Motion.quick) { browser.prefs.toggle(f.url, f.title) }; chose(f) } label: {
                        Text(f.title).inter(17, 510, on ? Look.text : Look.faint).padding(.horizontal, 17).frame(height: 44 * grow)
                            .background { Capsule().fill(Look.raised).opacity(on ? 1 : 0).scaleEffect(on ? 1 : 0.82) }.contentShape(.capsule)
                    }
                    .buttonStyle(Quiet()).accessibilityAddTraits(on ? .isSelected : []).modifier(drift(2 + i / 2))
                    .onGeometryChange(for: CGPoint.self) { let r = $0.frame(in: .global); return CGPoint(x: r.midX, y: r.midY) } action: { [spots] in spots.at[f.title] = $0 }
                }
            }
        case .done: if !Motion.calm { ZStack { if here { Lesson() } }.frame(height: 216, alignment: .top).scaleEffect(wide ? 0.8 : 1, anchor: .top).frame(height: wide ? 172 : nil, alignment: .top).padding(.top, wide ? 0 : 6).modifier(drift(3)) }
        default: EmptyView()
        }
    }
    private var title: String { switch step { case .hello: "Welcome to Aphelion"; case .engine: "Choose your search engine"; case .favorites: "Choose your favorites"; case .lock: "Lock private tabs"; case .done: "Aphelion is ready" } }
    private var words: String {
        switch step {
        case .hello: "A browser that blocks ads and trackers.\nSetting it up takes a minute."
        case .engine: "It finds what you type in the bar."
        case .favorites: "They show up on your home screen."
        case .lock: "\(Lock.name == "your passcode" ? "Your passcode" : Lock.name) opens your private tabs.\nNobody else can see them."
        case .done: Motion.calm ? "Swipe the bar sideways to change tab.\nSwipe it up to see all tabs." : "The bar is how you get around."
        }
    }
}

/// Shows the two swipes on a small copy of the bar, over and over.
private struct Lesson: View {
    @State private var start = Date.now
    private static let sites = ["Wikipedia", "GitHub", "Spotify"], round = 7.2
    var body: some View {
        TimelineView(.animation) { c in
            let t = max(0, c.date.timeIntervalSince(start) - 0.6).truncatingRemainder(dividingBy: Self.round), up = t > Self.round / 2
            // First half: sideways. Second half: up, wait, and down again.
            let side = Self.ease(t, 0.7, 1.5) - Self.ease(t, 6.9, 7.2), rise = Self.ease(t, 4.2, 5.0) - Self.ease(t, 6.3, 6.9)
            let finger = up ? Self.ease(t, 3.8, 4.1) - Self.ease(t, 5.2, 5.5) : Self.ease(t, 0.3, 0.6) - Self.ease(t, 1.7, 2.0)
            VStack(spacing: 18) {
                ZStack(alignment: .bottom) {
                    HStack(spacing: 10) { ForEach(0..<3) { i in
                        let r = min(1, max(0, rise * 1.3 - Double(abs(i - 1)) * 0.15))
                        Text(Self.sites[i]).inter(11, 510, i == 1 ? Look.text : Look.dim).frame(width: 74, height: 96).background(i == 1 ? Look.raised : Look.card2, in: .rect(cornerRadius: 14, style: .continuous))
                            .scaleEffect(0.7 + 0.3 * r, anchor: .bottom).offset(y: (1 - r) * 34).opacity(r)
                    } }.offset(y: -68)
                    HStack(spacing: 8) {
                        ZStack { ForEach(0..<2) { i in Text(Self.sites[i]).inter(15, 400).offset(x: (Double(i) - side) * 190).opacity(max(0, 1 - abs(Double(i) - side) * 1.9)) } }.frame(width: 190, height: 46).background(Look.card2).clipShape(.capsule)
                        Text("3").inter(12, 590, Look.bg).frame(width: 20, height: 20).background(Look.text, in: .rect(cornerRadius: 6)).frame(width: 46, height: 46).background(Look.card2, in: .capsule)
                    }.offset(y: -rise * 6)
                    Circle().fill(.white.opacity(0.9)).frame(width: 26, height: 26).scaleEffect(1.5 - 0.5 * finger).opacity(finger * 0.9)
                        .offset(x: up ? -27 : 34 - side * 122, y: -10 - (up ? rise * 74 : 0))
                }
                .frame(width: 264, height: 172, alignment: .bottom).dynamicTypeSize(.large)
                ZStack { Text(up ? "Swipe up to see all tabs" : "Swipe sideways to change tab").inter(15, 400, Look.mid).multilineTextAlignment(.center).id(up).transition(.blurReplace) }.animation(Motion.move, value: up)
            }
        }
        .accessibilityHidden(true)
        .overlay { Color.clear.accessibilityElement().accessibilityLabel("Swipe the bar sideways to change tab. Swipe it up to see all tabs.") }
    }
    private static func ease(_ t: Double, _ a: Double, _ b: Double) -> Double { let x = min(1, max(0, (t - a) / (b - a))); return x * x * x * (x * (x * 6 - 15) + 10) }
}
