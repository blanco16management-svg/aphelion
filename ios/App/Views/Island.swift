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

/// Around the island: a line of light while a page loads, and a small galaxy that gathers when you pull a page down.
struct Halo: View {
    let browser: Browser, stage: Stage
    @State private var ring = Ring()
    var body: some View {
        let tab = browser.current, place = Island.place(stage.size, stage.safe.top)
        let on = stage.opened && stage.intro == nil && !stage.overview && !browser.typing && !(browser.isPrivate && browser.sealed) && (!tab.atHome || tab.leaving)
        TimelineView(.animation(paused: !(tab.pulling || on && tab.loading || ring.busy))) { time in
            Canvas { c, size in ring.draw(c, size, time.date.timeIntervalSinceReferenceDate, tab, on, place, safe: stage.safe.top) }
        }
        .frame(height: stage.safe.top + 130).frame(maxHeight: .infinity, alignment: .top)
        .opacity(1 - min(1, stage.t * 4)).ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
}

/// How all of that moves. It only runs while there is something to see.
@Observable final class Ring {
    private(set) var busy = false
    @ObservationIgnored private var last = 0.0
    @ObservationIgnored private var tab: UUID?
    /// How far the line has come, how long it has been waiting to show, and its last flash.
    @ObservationIgnored private var part = 0.0
    @ObservationIgnored private var wait = 0.0
    @ObservationIgnored private var flash = 0.0
    @ObservationIgnored private var over = -1.0
    /// How much the black shape is larger than the island: on the sides, above and below. And how much of it there is on phones without one.
    @ObservationIgnored private var side = Spring()
    @ObservationIgnored private var up = Spring()
    @ObservationIgnored private var down = Spring()
    @ObservationIgnored private var here = Spring()
    /// How close the stars are, how far they have turned, and how long ago you let go.
    @ObservationIgnored private var near = 0.0
    @ObservationIgnored private var turn = 0.0
    @ObservationIgnored private var go = -1.0
    @ObservationIgnored private var run = 0.0

    private struct Spring {
        var x = 0.0, v = 0.0
        mutating func to(_ g: Double, _ dt: Double, _ stiff: Double, _ damp: Double) { var t = dt; while t > 0 { let h = min(t, 0.004); v += ((g - x) * stiff - v * damp) * h; x += v * h; t -= h } }
    }
    private struct Star { let r, a, size, late, far, from: Double, color: Color }
    /// Two arms and a bright middle, like the large one.
    private static let count = 380
    private static let stars: [Star] = (0..<count).map { i in
        func h(_ n: Double) -> Double { let x = sin(Double(i) * 12.9898 + n * 78.233) * 43758.5453; return x - x.rounded(.down) }
        let r = i < 90 ? 1 + 13 * h(1) * h(8) : 8 + 62 * pow(h(1), 0.8), arm = Double(i % 2) * .pi, wide = i % 7 == 0 ? 2.4 : 0.62, a = i < 90 ? h(2) * 2 * .pi : arm + 1.85 * log(r / 7) + (h(2) + h(9) - 1) * wide
        let c = r < 13 ? Color(red: 1, green: 0.87, blue: 0.66) : h(3) < 0.14 ? Color(red: 1, green: 0.62, blue: 0.70) : h(3) < 0.6 ? Color(red: 0.70, green: 0.82, blue: 1) : .white
        return Star(r: r, a: a, size: 0.42 + 0.95 * pow(h(4), 5), late: h(5), far: 90 + 70 * h(6), from: h(7) * 2 * .pi, color: c)
    }

    /// A place on the edge of a capsule: 0 is the top in the middle, and from there it goes around like a clock.
    static func rim(_ b: CGRect, _ t: Double) -> CGPoint {
        let r = Double(b.height) / 2, l = max(0, Double(b.width) - 2 * r), whole = 2 * l + 2 * .pi * r; var d = (t - t.rounded(.down)) * whole; let x = Double(b.midX), y = Double(b.midY)
        if d < l / 2 { return CGPoint(x: x + d, y: y - r) }; d -= l / 2
        if d < .pi * r { let a = d / r - .pi / 2; return CGPoint(x: x + l / 2 + cos(a) * r, y: y + sin(a) * r) }; d -= .pi * r
        if d < l { return CGPoint(x: x + l / 2 - d, y: y + r) }; d -= l
        if d < .pi * r { let a = d / r + .pi / 2; return CGPoint(x: x - l / 2 + cos(a) * r, y: y + sin(a) * r) }; d -= .pi * r
        return CGPoint(x: x - l / 2 + d, y: y - r)
    }
    private static func line(_ b: CGRect, _ to: Double) -> Path { Path { p in p.move(to: rim(b, 0)); let n = max(2, Int(to * 120)); for i in 1...n { p.addLine(to: rim(b, min(0.99999, to * Double(i) / Double(n)))) } } }
    private static func soft(_ x: Double) -> Double { let x = min(1, max(0, x)); return x * x * (3 - 2 * x) }

    func draw(_ c: GraphicsContext, _ size: CGSize, _ now: Double, _ t: Tab, _ on: Bool, _ island: CGRect?, safe: CGFloat) {
        let dt = last == 0 || now - last > 0.2 ? 0.008 : max(0, now - last), calm = Motion.calm; last = now
        if tab != t.id { tab = t.id; part = 0; wait = 0; flash = 0; over = -1; near = 0; go = -1 }

        // The line. A page that is there right away doesn't get one.
        let loading = on && t.loading; wait = loading ? wait + dt : 0
        if t.spun, go < 0 { go = 0; run = 0 }; if go >= 0 { go += dt; run += dt * (0.35 + 0.75 * Self.soft(go / 0.5)) }
        let begun = part > 0 || wait > 0.16 && (island != nil || t.spun)
        if loading, begun, over < 0 { part = max(part, 0.001); part += (max(t.progress, 0.06) - part) * (1 - exp(-dt * 5)) + dt * 0.012 * (1 - part) }
        else if part > 0 || go > 0 {
            // Stopped halfway, it just goes away. Done, it closes and lights up once.
            if over < 0, go < 0 || go > 0.75 { if t.progress > 0.99 || go > 0, on { part += (1 - part) * (1 - exp(-dt * 16)) + dt * 0.4; if part >= 0.997 { part = 1; over = 0; flash = 1; if go > 0 { Feel.touch(0.5) } } } else { over = 0 } }
        }
        if over >= 0 { over += dt; if loading, over > 0.3, go < 0 { over = -1; part = 0; wait = 0 } }
        flash *= exp(-dt * 6)

        // The black shape grows out of the island, like the ones from iOS.
        let pull = t.pulling && go < 0 ? min(1.3, t.pulled / Tab.need) : 0, lined = (part > 0 || go >= 0) && over < 0.14, open = calm ? 0 : pull
        near += (open - near) * (1 - exp(-dt * (t.pulling ? 40 : 14)))
        let quick = t.pulling && go < 0, stiff = quick ? 900.0 : 300, damp = quick ? 60.0 : 24, base = lined || pull > 0.02 ? 5.0 : 0
        side.to(base + 17 * open, dt, stiff, damp); up.to(min(base, 5) + 2 * open, dt, stiff, damp); down.to(base + 64 * open, dt, stiff, damp); here.to(pull > 0.04 || go >= 0 && lined ? 1 : 0, dt, 260, 25)
        let gone = !loading && !t.pulling && abs(side.x) < 0.05 && abs(down.x) < 0.05 && abs(side.v) < 1 && here.x < 0.01 && !lined
        if gone { part = 0; over = -1; go = -1; near = 0; flash = 0; if t.spun { Task { t.spun = false } } }
        if busy == gone { Task { busy = !gone } }
        guard !gone else { return }

        let i = island ?? CGRect(x: size.width / 2 - 44, y: -54 + (Double(safe) + 62) * here.x, width: 88, height: 34)
        let box = CGRect(x: i.minX - side.x, y: i.minY - up.x, width: i.width + 2 * side.x, height: i.height + up.x + down.x), shape = Path(roundedRect: box, cornerRadius: min(box.height / 2, i.height / 2 + 5 + max(0, down.x - 5) * 0.34), style: .continuous)
        c.fill(shape, with: .color(.black))
        var c = c; c.clip(to: shape)

        // The stars come from all sides, form a small galaxy, and are swallowed when you let go. A few of them keep running around.
        turn += dt * (0.7 + 2.2 * Self.soft((near - 0.8) * 5) + 7 * Self.soft(go / 0.3)); let edge = i.insetBy(dx: -side.x * 0.52, dy: -min(side.x, 6) * 0.52)
        if near > 0.01 || go >= 0, !calm {
            let mid = CGPoint(x: i.midX, y: i.maxY + 4 + 29 * min(1.1, max(near, go >= 0 ? 1 : 0))), full = go >= 0 ? 1 : near, color = t.isPrivate
            let glow = Self.soft(full * 1.3 - 0.4) * (go < 0 ? 1 : 1 - Self.soft(go / 0.28))
            // Flat like the galaxy itself, and soft all the way out.
            func fog(_ r: Double, _ k: Color, _ a: Double) { var c = c; c.translateBy(x: mid.x, y: mid.y); c.rotate(by: .radians(-0.17)); c.scaleBy(x: 1, y: 0.5); c.fill(Path(ellipseIn: CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r)), with: .radialGradient(Gradient(stops: [.init(color: k.opacity(a * glow), location: 0), .init(color: k.opacity(a * glow * 0.32), location: 0.35), .init(color: k.opacity(0), location: 1)]), center: .zero, startRadius: 0, endRadius: r)) }
            if glow > 0.01 { fog(66 * glow, color ? .white : Color(red: 0.45, green: 0.55, blue: 1), 0.20); fog(26 * glow, color ? .white : Color(red: 1, green: 0.82, blue: 0.56), 0.85); fog(9 * glow, .white, 0.9) }
            for (n, s) in Self.stars.enumerated() {
                let e = Self.soft(full * 1.55 - s.late * 0.55), a = s.a - turn - (1 - e) * 1.5, r = s.r * (1 + 0.06 * max(0, full - 1)), x = cos(a) * r, y = sin(a) * r * 0.42
                var p = CGPoint(x: mid.x + x * 0.985 + y * 0.17 + cos(s.from) * s.far * (1 - e), y: mid.y + y * 0.985 - x * 0.17 + sin(s.from) * s.far * 0.6 * (1 - e)), light = Self.soft(e * 1.4) * (0.55 + 0.45 * s.late)
                if go >= 0 {
                    let k = Self.soft((go - s.late * 0.16) / 0.34)
                    if n % 9 == 1 { let q = Self.rim(edge, Double(n) / Double(Self.count) + run + s.late * 0.02); p.x += (q.x - p.x) * k; p.y += (q.y - p.y) * k; light = max(light, k) * (over < 0 ? 1 : 1 - Self.soft(over / 0.2)) }
                    else { p.x += (i.midX - p.x) * k; p.y += (i.midY - p.y) * k; light *= 1 - k }
                }
                if light > 0.02 { c.fill(Path(ellipseIn: CGRect(x: p.x - s.size, y: p.y - s.size, width: 2 * s.size, height: 2 * s.size)), with: .color((color ? .white : s.color).opacity(light))) }
            }
        }

        // The line of light. Reduce Motion shows your pull with it as well.
        let far = calm && pull > 0 ? min(1, pull) : part; guard far > 0.002 else { return }
        let lit = min(1, side.x / 4) * (over < 0 ? 1 : 1 - Self.soft((over - 0.1) / 0.25)); guard lit > 0.01 else { return }
        let path = Self.line(edge, far), head = Self.rim(edge, min(0.99999, far)), tail = GraphicsContext.Shading.conicGradient(Gradient(stops: [.init(color: .white.opacity((over < 0 ? 0.35 : 1) * lit), location: 0), .init(color: .white.opacity(lit), location: max(0.02, far))]), center: CGPoint(x: edge.midX, y: edge.midY), angle: .degrees(-90))
        if flash > 0.02 { c.drawLayer { l in l.addFilter(.blur(radius: 3)); l.stroke(path, with: .color(.white.opacity(flash * lit)), lineWidth: 5) } }
        c.stroke(path, with: tail, style: StrokeStyle(lineWidth: 1.8 + flash, lineCap: .round, lineJoin: .round))
        func shine(_ p: CGPoint, _ r: Double, _ a: Double) { c.fill(Path(ellipseIn: CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)), with: .radialGradient(Gradient(colors: [.white.opacity(a * lit), .clear]), center: p, startRadius: 0, endRadius: r)) }
        if over < 0, !calm { shine(head, 8, 0.9); shine(Self.rim(edge, (now * 0.6 - (now * 0.6).rounded(.down)) * far), 6, 0.55) }
    }
}
