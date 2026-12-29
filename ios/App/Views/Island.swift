import SwiftUI

/// Where the Dynamic Island is. iOS doesn't tell, so this knows the phones that have one.
enum Island {
    private static let model: String = {
        if let s = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] { return s }
        var u = utsname(); uname(&u); return withUnsafeBytes(of: &u.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }()
    /// Nil when there is none, or when the phone lies on its side.
    static func place(_ size: CGSize, _ safe: CGFloat, model m: String = model) -> CGRect? {
        guard size.height > size.width, safe >= 59, m != "iPhone19,4" else { return nil }
        let w: CGFloat = m == "iPhone19,2" || m == "iPhone19,3" ? 95 : 126; return CGRect(x: (size.width - w) / 2, y: safe - 48, width: w, height: 37)
    }
}

/// The light around the island. A line runs around it while a page loads, what Aphelion has to say opens it, a speed test runs in it, and behind
/// a page that you pull down lies the galaxy, with the island as its middle.
struct Halo: View {
    let browser: Browser, stage: Stage
    @State private var ring = Ring()
    @ScaledMetric(relativeTo: .body) private var grow: CGFloat = 1
    var body: some View {
        let tab = browser.current, place = Island.place(stage.size, stage.safe.top), m = browser.meter
        let free = stage.opened && stage.intro == nil && !browser.speeding, on = free && !stage.overview && !browser.typing && !(browser.isPrivate && browser.sealed) && (!tab.atHome || tab.leaving)
        let testing = browser.probing && place != nil && free, note = place != nil && free && !testing ? browser.note : nil, words = note.map { Ring.half(width($0)) } ?? 0
        let need = testing ? Gauge.need(stage.size, place) : note == nil ? nil : Ring.Need(half: words, tall: 34 * grow)
        ZStack(alignment: .topLeading) {
            Pane(ring: ring, scene: .init(tab: tab, on: on, room: .init(size: stage.size, top: stage.safe.top, island: place), need: need, test: testing ? { m.rush } : nil,
                                          moving: tab.pulling || on && tab.loading || need != nil, color: !tab.isPrivate))
                .accessibilityHidden(true).allowsHitTesting(false)
            if let place, free, !testing, !(browser.isPrivate && browser.sealed) { around(place, tab).position(x: place.midX, y: (place.maxY + (tab.atHome ? 26 : 11)) / 2) }
            if let n = note, let place {
                HStack(spacing: 8) { if let i = n.icon { Icon(i, 17).foregroundStyle(Look.mid) }; Text(n.text).inter(15, 510).lineLimit(1) }
                    .fixedSize().position(x: place.midX, y: place.maxY + 17 * grow - 1).allowsHitTesting(false).id(n.text).transition(.emerge)
            }
            if testing, let place { Gauge(browser: browser, stage: stage, ring: ring, place: place).transition(.emerge) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading).ignoresSafeArea()
        // A long message needs the room of the clock and the battery. They come back once the island has let go of it.
        .task(id: testing || note != nil && words > stage.size.width / 2 - 104) { let wide = testing || note != nil && words > stage.size.width / 2 - 104; if !wide, stage.wide { try? await Task.sleep(for: .milliseconds(240)) }; if !Task.isCancelled { stage.wide = wide } }
        // The phone lies on its side now, and there is no island there.
        .onChange(of: browser.probing && place == nil) { _, lost in if lost { browser.probing = false; browser.speeding = true } }
    }
    private func width(_ n: Note) -> Double { Double((n.text as NSString).size(withAttributes: [.font: UIFont.inter(15 * grow, 510), .kern: -0.18 * grow]).width) + (n.icon == nil ? 0 : 25) }

    /// It gives a little under your finger. A tap goes to the top of the page.
    private func around(_ i: CGRect, _ tab: Tab) -> some View {
        Color.clear.contentShape(.rect).frame(width: i.width + 72, height: i.maxY + (tab.atHome ? 26 : 11)).accessibilityHidden(true)
            .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .global).onChanged { _ in ring.touch() }.onEnded { v in
                ring.leave(); guard hypot(v.translation.width, v.translation.height) < 10, !tab.atHome, !stage.overview, let s = tab.web?.scrollView else { return }
                Feel.touch(0.55); s.setContentOffset(CGPoint(x: s.contentOffset.x, y: 0), animated: true); tab.small = false
            })
    }
}

/// What stands in the island comes out of it once there is room, and is gone before it closes.
private struct Emerge: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View { content.scaleEffect(on || Motion.calm ? 1 : 0.92, anchor: .top).blur(radius: on || Motion.calm ? 0 : 7).opacity(on ? 1 : 0) }
}
extension AnyTransition {
    static var emerge: AnyTransition {
        let m = AnyTransition.modifier(active: Emerge(on: false), identity: Emerge(on: true))
        return .asymmetric(insertion: m.animation(.smooth(duration: 0.34).delay(0.13)), removal: m.animation(.easeOut(duration: 0.09)))
    }
}

/// The speed test in the island. It counts up while the stars fly, and then the three results stand beside each other.
struct Gauge: View {
    let browser: Browser, stage: Stage, ring: Ring, place: CGRect
    @State private var held = false
    @State private var push: CGFloat = 0
    private static let tall: CGFloat = 124
    /// Nearly as wide as the screen, like a call that comes in.
    static func need(_ size: CGSize, _ place: CGRect?) -> Ring.Need { Ring.Need(half: Double(min(size.width, 440) / 2 - 14), tall: Double(tall)) }

    var body: some View {
        let m = browser.meter, mid = place.midX, top = place.minY, side: CGFloat = min(122, (min(stage.size.width, 440) - 28) / 2 * 0.65), done = m.phase == .done
        ZStack(alignment: .topLeading) {
            Color.clear.contentShape(.rect(cornerRadius: 44)).frame(width: min(stage.size.width, 440) - 22, height: place.height + Self.tall + 6).position(x: mid, y: top + (place.height + Self.tall) / 2)
                .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .global).onChanged { v in held = true; ring.touch(); push = max(0, -v.translation.height); ring.squeeze = Ring.soft(Double(push) / 110) }.onEnded(ended))
                .accessibilityElement().accessibilityLabel(spoken).accessibilityAddTraits([.isButton, .updatesFrequently]).accessibilityHint("Shows the details").accessibilityAction { open() }
            Group {
                Text("Speed test").inter(15, 400, Look.dim).fixedSize().position(x: 25 + (place.minX - 25) / 2, y: place.midY)
                if case .failed(let why) = m.phase {
                    VStack(spacing: 6) { Text("The test didn’t work").inter(17, 590); Text(why).inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(3) }.fixedSize().position(x: mid, y: top + 92).transition(.emerge)
                } else {
                    number(ring.down, "Mbps download", big: m.phase == .delay || m.phase == .down).position(x: m.phase == .delay || m.phase == .down ? mid : mid - side, y: top + (done ? 66 : 82)).opacity(m.phase == .delay ? 0.3 : 1)
                    if m.phase == .up || done { number(ring.up, "Mbps upload", big: !done).position(x: mid, y: top + (done ? 66 : 82)).transition(.emerge) }
                    if let d = m.delay { small("\(Int(d.rounded()))", "ms delay").position(x: mid + side, y: top + (done ? 66 : 82)).transition(.emerge) }
                    if done, let w = m.last?.words { Text(w).inter(15, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(2).fixedSize().position(x: mid, y: top + 131).transition(.emerge) }
                }
            }
            .opacity(1 - Double(push) / 80).allowsHitTesting(false).accessibilityHidden(true)
            Button { Feel.touch(0.4); close() } label: { Icon("x", 19).foregroundStyle(Look.dim).frame(width: 52, height: 48).contentShape(.rect) }
                .buttonStyle(Quiet()).accessibilityLabel(m.running ? "Stop" : "Close").position(x: 2 * mid - 25 - (place.minX - 25) / 2 + 14, y: place.midY).opacity(1 - Double(push) / 80)
        }
        .animation(Motion.calm ? nil : .smooth(duration: 0.55), value: m.phase).dynamicTypeSize(.large)
        .onChange(of: m.phase) { if case .failed = m.phase { Feel.no() }; if done { AccessibilityNotification.Announcement(spoken).post() }; if m.phase == .ready { browser.hush() } }
        // It closes by itself, but not under your finger, and not while VoiceOver reads it.
        .task(id: "\(m.phase)\(held)") { guard !m.running, !held, !UIAccessibility.isVoiceOverRunning else { return }; try? await Task.sleep(for: .seconds(9)); if !Task.isCancelled { close() } }
        .onDisappear { ring.leave(); ring.squeeze = 0 }
    }
    private func ended(_ v: DragGesture.Value) {
        held = false; ring.leave(); let up = -v.translation.height
        if up > 40 || -v.predictedEndTranslation.height > 110 { Feel.touch(0.5); return close() }
        withAnimation(Motion.quick) { push = 0 }; ring.squeeze = 0
        if hypot(v.translation.width, v.translation.height) < 10 { Feel.touch(0.5); open() }
    }
    private func close() { browser.hush() }
    private func open() { withAnimation(Motion.move) { browser.probing = false; browser.speeding = true } }
    private var spoken: String {
        let m = browser.meter
        if let l = m.last { return "Speed test. \(Speed.number(l.down)) Mbps download, \(Speed.number(l.up)) Mbps upload, \(Int(l.delay.rounded())) ms delay. \(l.words)" }
        if case .failed(let why) = m.phase { return "The test didn’t work. \(why)" }
        return m.phase == .up ? "Speed test. \(ring.up.text) Mbps upload" : "Speed test. \(ring.down.text) Mbps download"
    }
    /// One number for its whole life. It only gets smaller when the next one needs the middle.
    private func number(_ d: Digits, _ name: String, big: Bool) -> some View { Reading(digits: d, name: name, big: big) }
    private func small(_ n: String, _ name: String) -> some View { ZStack { Text(n).inter(28, 590).monospacedDigit().fixedSize(); Text(name).inter(13, 400, Look.dim).fixedSize().offset(y: 26) } }
    private struct Reading: View {
        let digits: Digits, name: String, big: Bool
        var body: some View {
            ZStack {
                Text(digits.text).inter(64, 590).monospacedDigit().lineLimit(1).fixedSize().scaleEffect(big ? 1 : 28 / 64)
                Text(name).inter(big ? 15 : 13, 400, Look.dim).fixedSize().offset(y: big ? 46 : 26)
            }
        }
    }
}
