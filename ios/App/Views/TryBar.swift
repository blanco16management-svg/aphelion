import SwiftUI

/// The bar in small, and you try it yourself: sideways for the next tab, up for all of them. It follows your finger exactly like the real one.
struct TryBar: View {
    let here: Bool, small: Bool
    /// You did the first or the second swipe. Where the bar is on the screen, so stars can come out of it.
    let did: (Int, CGPoint) -> Void
    @State private var page = 0
    @State private var x: CGFloat = 0
    /// 0 is the page, 1 is all tabs.
    @State private var up: CGFloat = 0
    @State private var way: Axis?
    @State private var step = 0
    @State private var touched = false
    @State private var middle = CGPoint.zero
    @State private var finger = Finger()
    private static let sites = ["Wikipedia", "GitHub", "Spotify"], gap: CGFloat = 14
    private var wide: CGFloat { small ? 220 : 256 }
    private var tall: CGFloat { small ? 118 : 172 }

    var body: some View {
        VStack(spacing: small ? 12 : 18) {
            VStack(spacing: small ? 10 : 14) {
                pages.frame(width: wide, height: tall)
                bar
            }
            ZStack { Text(words).inter(17, 510).multilineTextAlignment(.center).id(step).transition(Motion.calm ? .opacity : AnyTransition(.blurReplace)) }.animation(Motion.move, value: step).frame(height: 24)
        }
        .accessibilityElement(children: .ignore).accessibilityLabel("Swipe the bar sideways to change tab. Swipe it up to see all tabs.")
        .onChange(of: here) { if !here { withAnimation(Motion.move) { up = 0; x = 0 } } }
    }
    private var words: String { switch step { case 0: "Swipe the bar sideways"; case 1: "Now swipe it up"; default: "That’s all there is to it" } }

    private var pages: some View {
        ZStack {
            ForEach(0..<3) { i in
                // Side by side while you swipe. As small pictures next to each other when you see all of them.
                let far = CGFloat(i - page), k = 1 - 0.66 * up, row = CGFloat(i - 1) * (wide * 0.34 + 9), side = far * (wide + Self.gap) + x
                VStack(alignment: .leading, spacing: 9) {
                    Text(Self.sites[i]).inter(24, 590)
                    ForEach(0..<4) { n in Capsule().fill(Look.text.opacity(0.10)).frame(width: wide * [0.78, 0.64, 0.72, 0.4][n], height: 9) }
                }
                .dynamicTypeSize(.large).padding(22).frame(width: wide, height: tall, alignment: .topLeading)
                .background(i == page ? Look.raised : Look.card2, in: .rect(cornerRadius: 24 / k * (0.55 + 0.45 * k), style: .continuous))
                .scaleEffect(k).offset(x: side * (1 - up) + row * up, y: -6 * up)
                .opacity(max(0, 1 - max(0, abs(side) / (wide + Self.gap) - 0.12) * (1 - up) * 1.16))
            }
        }
    }
    private var bar: some View {
        HStack(spacing: 8) {
            // The names follow each other as closely as in the real bar, and stay where they are when a page locks in.
            ZStack { ForEach(0..<3) { i in let far = CGFloat(i - page) + x / (wide + Self.gap); Text(Self.sites[i]).inter(15).offset(x: far * (wide - 54) * 0.46).opacity(1 - pow(min(1, abs(Double(far))), 1.7)) } }
                .frame(width: wide - 54, height: 46).mask { Fade(on: x != 0) }.modifier(Piece(finger: finger, give: 0.975))
            ZStack { Knob(corner: 6).frame(width: 20, height: 20); Text("3").inter(12, 590, Look.bg) }.frame(width: 46, height: 46).modifier(Piece(finger: finger, give: 0.92))
        }
        .gesture(Watch(finger: finger))
        .dynamicTypeSize(.large).offset(y: -up * 5).contentShape(.rect.inset(by: -14))
        .onGeometryChange(for: CGPoint.self) { let r = $0.frame(in: .global); return CGPoint(x: r.midX, y: r.midY) } action: { middle = $0 }
        .overlay { if here, !touched, !Motion.calm, step < 2 { Ghost(up: step == 1, far: wide * 0.42).allowsHitTesting(false).transition(.opacity) } }
        .highPriorityGesture(DragGesture(minimumDistance: 6, coordinateSpace: .global).onChanged(pull).onEnded(drop))
    }

    private func pull(_ v: DragGesture.Value) {
        if way == nil { way = abs(v.translation.width) > abs(v.translation.height) ? .horizontal : .vertical; Feel.touch(0.4); withAnimation(Motion.quick) { touched = true } }
        if way == .horizontal { let w = v.translation.width, open = w < 0 ? page < 2 : page > 0; x = open ? w : w / 3.4 } else {
            let was = up; up = min(1.08, max(0, -v.translation.height / 120)); if (was > 0.45) != (up > 0.45) { Feel.step() }
        }
    }
    private func drop(_ v: DragGesture.Value) {
        defer { way = nil }
        if way == .horizontal {
            let w = v.translation.width, go = w + (v.predictedEndTranslation.width - w) * 0.5, next = page + (go < 0 ? 1 : -1)
            guard abs(go) > wide * 0.3, (0..<3).contains(next) else { withAnimation(Motion.move) { x = 0 }; return again() }
            // The page that was next is this one now, exactly where your finger left it.
            let far = CGFloat(next - page) * (wide + Self.gap); page = next; x += far; Feel.touch()
            withAnimation(Motion.move) { x = 0 }
            learned(0)
        } else {
            let open = up > 0.45 || v.predictedEndTranslation.height < -150
            withAnimation(Motion.move) { up = open ? 1 : 0 }
            guard open else { return again() }
            Feel.touch(); learned(1)
            Task { try? await Task.sleep(for: .seconds(1.5)); if way == nil { withAnimation(Motion.move) { up = 0 } } }
        }
    }
    private func learned(_ n: Int) { did(n, middle); if step == n { withAnimation(Motion.move) { step = n + 1 } }; again() }
    /// The hint comes back when you wait.
    private func again() { Task { try? await Task.sleep(for: .seconds(step == 1 ? 0.7 : 2)); if way == nil { withAnimation(Motion.quick) { touched = false } } } }
}

/// A light that shows where your finger goes, over and over, until you do it yourself.
private struct Ghost: View {
    let up: Bool, far: CGFloat
    @State private var start = Date.now
    var body: some View {
        TimelineView(.animation) { c in
            let t = c.date.timeIntervalSince(start).truncatingRemainder(dividingBy: 2.1), e = { (a: Double, b: Double) -> Double in let x = min(1, max(0, (t - a) / (b - a))); return x * x * (3 - 2 * x) }
            let go = e(0.55, 1.25), on = e(0.2, 0.45) - e(1.2, 1.5)
            Circle().fill(.white).frame(width: 24, height: 24).scaleEffect(1.7 - 0.7 * e(0.2, 0.5)).opacity(on * 0.9)
                .offset(x: up ? -27 : far * 0.5 - far * go - 27, y: up ? 4 - 66 * go : 0)
        }.id(up)
    }
}
