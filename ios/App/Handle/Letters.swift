#if HANDLES
import SwiftUI

/// A name in huge letters. Grey while you type, and when it is free the light runs through it from the @ to the last letter.
/// However long it is, it stays on one line.
struct Letters: View {
    enum Light { case dim, free, no }
    let name: String, light: Light, room: CGFloat
    /// The line where you write.
    var writing = false
    /// What stands there before you type.
    var ghost = "name"
    /// Goes up by one for every no, and the letters shake their head.
    var noes = 0
    private static let size: CGFloat = 118, tight: CGFloat = -4.5

    var body: some View {
        let shown = name.isEmpty ? ghost : name, all = Array("@" + shown), k = Self.fits("@" + shown, room - (writing ? 12 : 0))
        HStack(spacing: Self.tight) {
            ForEach(Array(all.enumerated()), id: \.offset) { i, c in
                Text(String(c)).font(Font(UIFont.inter(Self.size, 590))).fixedSize().contentTransition(.opacity)
                    .foregroundStyle(color(i)).animation(Motion.calm ? Motion.quick : .smooth(duration: 0.42).delay(light == .free ? Double(i) * 0.03 : 0), value: light)
                    .transition(Motion.calm ? AnyTransition.opacity : .asymmetric(insertion: AnyTransition(.blurReplace).combined(with: .scale(scale: 0.82)), removal: .opacity))
                if writing, name.isEmpty ? i == 0 : i == all.count - 1 { caret }
            }
        }
        .fixedSize().scaleEffect(k).frame(width: room, height: Self.size * 1.16 * max(k, 0.42))
        .modifier(Shake(n: CGFloat(noes))).animation(Motion.calm ? nil : .linear(duration: 0.42), value: noes)
        .animation(Motion.calm ? nil : .smooth(duration: 0.26), value: shown).dynamicTypeSize(.large)
        .accessibilityElement(children: .ignore).accessibilityLabel("@" + name).accessibilityAddTraits(.isStaticText)
    }
    private func color(_ i: Int) -> Color {
        guard !name.isEmpty else { return i == 0 ? Look.dim : Color(hex: 0x3A3C42) }
        return switch light { case .dim: Look.dim; case .free: Look.text; case .no: Look.red }
    }
    private var caret: some View {
        TimelineView(.periodic(from: .now, by: 0.56)) { t in
            Capsule().fill(Look.accent).frame(width: 5, height: Self.size * 0.78).opacity(Int(t.date.timeIntervalSinceReferenceDate / 0.56) % 2 == 0 ? 1 : 0.12)
        }.frame(width: 5).padding(.leading, 9)
    }
    /// How much smaller it has to be to fit.
    private static func fits(_ s: String, _ room: CGFloat) -> CGFloat {
        let w = (s as NSString).size(withAttributes: [.font: UIFont.inter(size, 590)]).width + CGFloat(s.count - 1) * tight + 14
        return min(1, room / max(w, 1))
    }
}

/// No, as you would say it without words.
private struct Shake: GeometryEffect {
    var n: CGFloat
    var animatableData: CGFloat { get { n } set { n = newValue } }
    func effectValue(size: CGSize) -> ProjectionTransform { let f = n - n.rounded(.down); return ProjectionTransform(CGAffineTransform(translationX: Motion.calm ? 0 : sin(f * .pi * 5) * 9 * (1 - f), y: 0)) }
}

/// Held long enough, it's yours. It empties when you press, and fills up while you hold.
struct Hold: View {
    let text: String, on: Bool, busy: Bool
    /// From 0 to 1 while you hold, and 0 again when you let go too soon.
    let going: (Double) -> Void, done: () -> Void
    @State private var full: CGFloat = 1
    @State private var down = false
    @State private var run: Task<Void, Never>?
    static let time = 1.15

    var body: some View {
        let label = busy ? "One moment" : down ? "Keep holding" : text
        ZStack {
            Capsule().fill(Look.raised); Text(label).inter(17, 560, on || busy ? Look.text : Look.dim)
            ZStack { Capsule().fill(Look.button); Text(label).inter(17, 560, Look.bg) }.mask(alignment: .leading) { GeometryReader { g in Rectangle().frame(width: g.size.width * (on || busy ? full : 0)) } }
        }
        .lineLimit(1).minimumScaleFactor(0.7).frame(height: 56).frame(maxWidth: 400).contentShape(.capsule).scaleEffect(down ? 0.975 : 1).animation(.smooth(duration: 0.25), value: down).animation(Motion.move, value: on)
        .onLongPressGesture(minimumDuration: Self.time, maximumDistance: 90) { finish() } onPressingChanged: { press($0) }
        .disabled(!on || busy)
        // Without holding, for VoiceOver, Voice Control and switches.
        .accessibilityElement().accessibilityLabel(busy ? "One moment" : text).accessibilityAddTraits(.isButton).accessibilityRespondsToUserInteraction(on && !busy).accessibilityAction { if on, !busy { done() } }
    }
    private func press(_ d: Bool) {
        guard d != down else { return }; down = d
        run?.cancel()
        guard d else { withAnimation(.smooth(duration: 0.3)) { full = 1 }; going(0); return }
        Feel.ready(); Feel.touch(0.5); let began = CACurrentMediaTime()
        withAnimation(.easeOut(duration: 0.10)) { full = 0 } completion: { if down { withAnimation(.linear(duration: Self.time - 0.12)) { full = 1 } } }
        run = Task { while !Task.isCancelled { let p = min(1, (CACurrentMediaTime() - began) / Self.time); going(p); Feel.gather(p); try? await Task.sleep(for: .milliseconds(Int(118 - 70 * p))) } }
    }
    private func finish() { run?.cancel(); down = false; full = 1; Feel.locked(); done() }
}
#endif
