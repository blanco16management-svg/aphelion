import SwiftUI
import CoreHaptics

/// Near-black, two greys and one light button, the same as on the desktop. Type and space do the grouping.
enum Look {
    static let bg = Color(hex: 0x08090A), card = Color(hex: 0x17181A), card2 = Color(hex: 0x1E1F22), raised = Color(hex: 0x2A2B2F)
    static let text = Color(hex: 0xF7F8F8), mid = Color(hex: 0xD0D6E0), dim = Color(hex: 0x8A8F98), faint = Color(hex: 0xA3A8B1)
    /// The bar, which lies on top of the page.
    static let plate = card.opacity(0.96)
    static let button = Color(hex: 0xE5E5E6), accent = Color(hex: 0x0A84FF), red = Color(hex: 0xF07070)
    /// No text or list gets wider than this, however wide the screen is.
    static let column: CGFloat = 560
}

/// Short and soft. Nothing bounces.
enum Motion {
    static let quick = Animation.smooth(duration: 0.24), move = Animation.smooth(duration: 0.38), slow = Animation.smooth(duration: 0.7)
    /// For small things that answer your finger right away.
    static let snap = Animation.smooth(duration: 0.18)
    static var calm: Bool {
        #if DEBUG
        if UserDefaults.standard.bool(forKey: "aphelion.calm") { return true }
        #endif
        return UIAccessibility.isReduceMotionEnabled
    }
}

extension Color {
    init(hex: UInt32) { self.init(.sRGB, red: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255) }
}

extension UIFont {
    /// Inter with any weight between 100 and 900, and the letter shapes Aphelion uses.
    static func inter(_ size: CGFloat, _ weight: CGFloat = 400) -> UIFont {
        let k = SIMD2(Double(size), Double(weight)); if let f = made[k] { return f }
        if made.count > 200 { made = [:] }
        let f = cut(size, weight); made[k] = f; return f
    }
    /// Working out a font takes time, and every word on the screen asks for one again and again. So each is made once.
    private static var made: [SIMD2<Double>: UIFont] = [:]
    private static func cut(_ size: CGFloat, _ weight: CGFloat) -> UIFont {
        let tag = { (s: String) in s.utf8.reduce(0) { $0 << 8 | Int($1) } }
        let axes: [Int: CGFloat] = [tag("wght"): weight, tag("opsz"): min(32, max(14, size))]
        let shapes = ["cv01", "ss03"].map { [UIFontDescriptor.FeatureKey(rawValue: kCTFontOpenTypeFeatureTag as String): $0, UIFontDescriptor.FeatureKey(rawValue: kCTFontOpenTypeFeatureValue as String): 1] as [UIFontDescriptor.FeatureKey: Any] }
        let d = UIFontDescriptor(fontAttributes: [.name: "InterVariable", UIFontDescriptor.AttributeName(rawValue: kCTFontVariationAttribute as String): axes, .featureSettings: shapes])
        return UIFont(descriptor: d, size: size)
    }
}

private struct InterFont: ViewModifier {
    let size: CGFloat, weight: CGFloat
    @ScaledMetric(relativeTo: .body) private var grow: CGFloat = 1
    func body(content: Content) -> some View {
        let s = size * grow, em: CGFloat = size >= 34 ? -0.03 : size >= 26 ? -0.026 : size >= 19 ? -0.018 : -0.012
        content.font(Font(UIFont.inter(s, weight))).tracking(s * em)
    }
}

extension View {
    /// Aphelion's own type. It grows with the text size chosen in the iPhone's settings.
    func inter(_ size: CGFloat, _ weight: CGFloat = 400, _ color: Color = Look.text) -> some View { modifier(InterFont(size: size, weight: weight)).foregroundStyle(color) }
}

/// The one light button on a screen.
struct MainButton: ButtonStyle {
    var small = false
    /// As wide as there is room for.
    var wide = false
    func makeBody(configuration c: Configuration) -> some View {
        c.label.inter(small ? 15 : 17, 560, Look.bg).lineLimit(1).minimumScaleFactor(0.8)
            .padding(.horizontal, small ? 20 : 30).frame(minWidth: small ? 0 : 220, maxWidth: wide ? .infinity : nil, minHeight: small ? 40 : 56)
            .background(c.isPressed ? Color(hex: 0xC6C7CA) : Look.button, in: .capsule).contentShape(.rect)
            .scaleEffect(c.isPressed ? 0.97 : 1).animation(c.isPressed ? .easeOut(duration: 0.08) : .smooth(duration: 0.3), value: c.isPressed)
            .onChange(of: c.isPressed) { if c.isPressed { Feel.touch(0.45) } }
    }
}

/// Everything else you can press: it dims a little while your finger is on it.
struct Quiet: ButtonStyle {
    /// How high the part is that you can tap. For words alone, which are lower than a finger.
    var high: CGFloat?
    init(_ high: CGFloat? = nil) { self.high = high }
    func makeBody(configuration c: Configuration) -> some View {
        c.label.frame(minWidth: high == nil ? nil : 44, minHeight: high).contentShape(.rect).opacity(c.isPressed ? 0.5 : 1).animation(.easeOut(duration: c.isPressed ? 0.05 : 0.25), value: c.isPressed)
    }
}

/// How words and rows come in: one after another, from the side you are going to.
struct Arrive: ViewModifier {
    let here: Bool, turn: Int, from: CGFloat
    func body(content: Content) -> some View {
        content.opacity(here ? 1 : 0).blur(radius: here || Motion.calm ? 0 : 6).offset(x: here || Motion.calm ? 0 : from)
            .animation(.smooth(duration: 0.5).delay(Double(turn) * 0.035), value: here)
    }
}

/// The same for things that come up from below, and leave all at once.
struct Rise: ViewModifier {
    let here: Bool, turn: Int, late: Double
    func body(content: Content) -> some View {
        content.opacity(here ? 1 : 0).offset(y: here || Motion.calm ? 0 : 14)
            .animation(here ? .smooth(duration: 0.55).delay(late + Double(turn) * 0.03) : .smooth(duration: 0.16), value: here)
    }
}

/// Pictures you press: they sink a little.
struct Sink: ButtonStyle {
    func makeBody(configuration c: Configuration) -> some View { c.label.scaleEffect(c.isPressed ? 0.97 : 1).opacity(c.isPressed ? 0.85 : 1).animation(c.isPressed ? .easeOut(duration: 0.1) : .smooth(duration: 0.3), value: c.isPressed) }
}

/// Small taps you can feel.
enum Feel {
    private static let soft = UIImpactFeedbackGenerator(style: .soft), firm = UIImpactFeedbackGenerator(style: .rigid), tick = UISelectionFeedbackGenerator()
    static func touch(_ strength: CGFloat = 0.6) { soft.impactOccurred(intensity: strength) }
    static func land() { firm.impactOccurred(intensity: 0.5) }
    static func step() { tick.selectionChanged() }
    static func done() { UINotificationFeedbackGenerator().notificationOccurred(.success) }
    static func no() { UINotificationFeedbackGenerator().notificationOccurred(.error) }

    // MARK: Longer ones, for the opening and the first start

    private static var motor: CHHapticEngine?, playing: CHHapticPatternPlayer?
    private typealias Event = CHHapticEvent
    private static func tap(_ at: Double, _ power: Double, _ sharp: Double) -> Event { Event(eventType: .hapticTransient, parameters: [.init(parameterID: .hapticIntensity, value: Float(power)), .init(parameterID: .hapticSharpness, value: Float(sharp))], relativeTime: at) }
    private static func hum(_ at: Double, _ length: Double, sharp: Double) -> Event { Event(eventType: .hapticContinuous, parameters: [.init(parameterID: .hapticIntensity, value: 1), .init(parameterID: .hapticSharpness, value: Float(sharp))], relativeTime: at, duration: length) }
    /// How strong a hum is over time.
    private static func curve(_ p: [(Double, Double)]) -> CHHapticParameterCurve { CHHapticParameterCurve(parameterID: .hapticIntensityControl, controlPoints: p.map { .init(relativeTime: $0.0, value: Float($0.1)) }, relativeTime: 0) }
    private static var awake = false
    private static func engine() -> CHHapticEngine? {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return nil }
        if let motor { return motor }
        guard let m = try? CHHapticEngine() else { return nil }
        m.playsHapticsOnly = true; m.isAutoShutdownEnabled = true
        // iOS calls these from its own thread, not the main one. Without @Sendable, Swift stops the app there.
        m.resetHandler = { @Sendable in Task { @MainActor in motor = nil; gust = nil; awake = false } }
        m.stoppedHandler = { @Sendable _ in Task { @MainActor in awake = false; gust = nil } }
        motor = m; return m
    }
    /// Starting the motor takes a moment. So it starts beside everything else, and the screen never waits for it.
    private static func start(_ then: (@MainActor @Sendable () -> Void)? = nil) {
        guard let m = engine() else { return }
        m.start { @Sendable e in Task { @MainActor in guard e == nil else { return }; awake = true; then?() } }
    }
    /// You will feel something soon.
    static func ready() { firm.prepare(); soft.prepare(); if !awake { start() } }
    private static func play(_ events: [Event], _ curves: [CHHapticParameterCurve] = []) {
        guard let m = engine() else { return }
        guard awake else { let asked = CACurrentMediaTime(); nonisolated(unsafe) let (e, c) = (events, curves); return start { if CACurrentMediaTime() - asked < 0.25 { play(e, c) } } }
        // A new one takes over from the one before, so fast fingers never get them on top of each other.
        try? playing?.stop(atTime: CHHapticTimeImmediate)
        guard let p = try? CHHapticPattern(events: events, parameterCurves: curves), let x = try? m.makePlayer(with: p) else { return }
        playing = x; if (try? x.start(atTime: CHHapticTimeImmediate)) == nil { awake = false }
    }
    /// The logo spins up and pours out: ticks that come closer together, a swell, and a soft landing. Slow is for the first start.
    static func pour(slow: Bool = false) {
        guard !Motion.calm else { return }; let k = slow ? 1.4 : 1
        let ticks = [0.10, 0.20, 0.28, 0.345, 0.40, 0.445, 0.485].enumerated().map { tap($1 * k, 0.14 + Double($0) * 0.055, 0.55) }
        play(ticks + [hum(0.10 * k, 0.95 * k, sharp: 0.08), tap(1.02 * k, slow ? 0.75 : 0.45, 0.14)], [curve([(0, 0), (0.10 * k, 0.04), (0.50 * k, slow ? 0.62 : 0.40), (0.78 * k, 0.20), (1.05 * k, 0)])])
    }
    /// The galaxy opens: one deep hit that rolls away, with stars in it.
    static func burst() {
        let stars = [0.30, 0.47, 0.60, 0.79, 0.93, 1.12, 1.35].enumerated().map { tap($1, 0.30 - Double($0) * 0.032, 0.85) }
        play([tap(0, 1, 0.12), tap(0.045, 0.8, 0.35), hum(0.02, 1.5, sharp: 0.10)] + stars, [curve([(0, 0.95), (0.12, 0.70), (0.55, 0.32), (1.5, 0)])])
    }
    private static var gust: CHHapticAdvancedPatternPlayer?, still: Task<Void, Never>?
    /// While you fly: as strong as you are fast, for as long as you move.
    static func wind(_ power: Double) {
        guard !Motion.calm, CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return }
        if gust == nil {
            guard power > 0.05 else { return }
            guard awake, let m = motor else { return start() }
            guard let p = try? CHHapticPattern(events: [hum(0, 20, sharp: 0.14)], parameters: [.init(parameterID: .hapticIntensityControl, value: 0, relativeTime: 0)]), let x = try? m.makeAdvancedPlayer(with: p) else { return }
            gust = x; try? x.start(atTime: CHHapticTimeImmediate)
        }
        try? gust?.sendParameters([.init(parameterID: .hapticIntensityControl, value: Float(min(1, power)), relativeTime: 0)], atTime: CHHapticTimeImmediate)
        still?.cancel(); still = Task { try? await Task.sleep(for: .milliseconds(140)); if !Task.isCancelled { try? gust?.stop(atTime: CHHapticTimeImmediate); gust = nil } }
    }
    /// The middle lights up.
    static func light() { play([tap(0, 0.8, 0.35), hum(0.02, 0.42, sharp: 0.10), tap(0.10, 0.35, 0.7)], [curve([(0, 0.6), (0.12, 0.35), (0.42, 0)])]) }
    /// The wave runs out and takes the junk along: a push, and then crackling.
    static func sweep(_ strict: Bool) {
        let k = strict ? 1.0 : 0.75, crackle = (0..<(strict ? 12 : 8)).map { i in tap(0.16 + Double(i) * (strict ? 0.055 : 0.075), 0.34 * k * (1 - Double(i) / 14), 0.9) }
        play([tap(0, k, 0.25), hum(0.02, 0.9, sharp: 0.2)] + crackle, [curve([(0, 0.6 * k), (0.25, 0.4 * k), (0.9, 0)])])
    }
    /// The ring runs around and clicks shut.
    static func close() {
        play((0..<14).map { i in let p = Double(i) / 13; return tap(0.04 + 0.78 * p, 0.16 + 0.30 * p, 0.5 + 0.4 * p) } + [tap(0.87, 1, 0.55), tap(0.93, 0.6, 0.2), hum(0.88, 0.4, sharp: 0.1)], [curve([(0, 1), (0.88, 0.5), (1.28, 0)])])
    }
    /// A star lights up: a bright little double tap, brighter for every one you have.
    static func star(_ n: Int) { play([tap(0, 0.42, min(1, 0.45 + Double(n) * 0.05)), tap(0.07, 0.75, min(1, 0.6 + Double(n) * 0.05))]) }
    /// The stars around the island: they gather in ticks that get stronger, click into a line, run off with it, and close it when the page is there.
    static func gather(_ p: Double) { firm.impactOccurred(intensity: 0.10 + 0.32 * p) }
    static func locked() { play([tap(0, 0.95, 0.70), tap(0.032, 0.40, 0.30)]) }
    static func away() { play([tap(0, 0.55, 0.25), hum(0.01, 0.34, sharp: 0.12)], [curve([(0, 0.50), (0.12, 0.26), (0.34, 0)])]) }
    static func closed() { play([tap(0, 0.42, 0.55), tap(0.075, 0.70, 0.30)]) }
    /// Home at last.
    static func arrive() {
        guard !Motion.calm else { return land() }
        play([tap(0, 0.6, 0.5), hum(0.03, 1.05, sharp: 0.14), tap(1.06, 1, 0.10), tap(1.11, 0.55, 0.30), tap(1.32, 0.24, 0.6), tap(1.50, 0.14, 0.7)], [curve([(0, 0.10), (0.55, 0.62), (0.90, 0.30), (1.05, 0)])])
    }
}
