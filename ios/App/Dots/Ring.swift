import SwiftUI

/// How the light moves. It only runs while there is something to see.
final class Ring {
    /// Everything for one picture. What the numbers mean stands in Island.metal.
    struct Picture {
        var on = false, body = SIMD4<Float>(), corner: Float = 18.5, black: Float = 1, island = true
        var edge: Float = 0, now = SIMD4<Float>(), was = SIMD4<Float>(), line = SIMD4<Float>(), even: Float = 0, clock: Float = 0
        /// The stars inside the island during a speed test: how far they have flown, and a moment ago, and their light. And where the real island is.
        var rush = SIMD4<Float>(), pill = SIMD4<Float>()
    }
    struct Room { var size: CGSize, top: CGFloat, island: CGRect? }
    /// What a message or a speed test needs below the island: half as wide as the black shape gets, and how far it opens down.
    struct Need: Equatable { var half: Double, tall: Double }
    /// A speed test: how fast the stars fly, and where to. 1 is into the island, -1 is out of it, 0 is done.
    struct Rush: Equatable { var hurry = 0.0, way = 1.0, down = 0.0, up = 0.0 }
    /// It goes where it should and stops there. Nothing wobbles.
    struct Spring {
        var x = 0.0, v = 0.0
        mutating func to(_ g: Double, _ dt: Double, _ quick: Double) { var t = dt; while t > 0 { let h = min(t, 0.004), w = 2 * .pi / quick; v += ((g - x) * w * w - v * 1.84 * w) * h; x += v * h; t -= h } }
        func still(_ g: Double) -> Bool { abs(x - g) < 0.06 && abs(v) < 1 }
    }

    /// There is something to see, or still something moving.
    private(set) var busy = false
    private(set) var touched = false
    /// What the numbers in the island show. They run after the real speed without a jump.
    let down = Digits(), up = Digits()
    /// How far you have pushed an open island back up, from 0 to 1.
    var squeeze = 0.0
    /// Something begins to move.
    var wake: (() -> Void)?
    private var last = 0.0
    private var tab: UUID?
    /// The line: where its head is, how long it is and how bright, both from 0 to 1. How long it has been waiting to show, its flash at the end, and how long ago that was.
    private var head = 0.0
    private var long = 0.0
    private var light = 0.0
    /// While it closes from the bottom up it is even. Later it has a head and a tail.
    private var even = 0.0
    private var wait = 0.0
    private var flash = 0.0
    private var over = -1.0
    /// How long ago you let go of the page.
    private var go = -1.0
    /// The stars: how far they have gathered and become the line, how far they have turned and how fast, and how bright they are.
    private var gathered = 0.0
    private var locked = 0.0
    private var turned = 0.0
    private var spin = 0.0
    private var stars = 0.0
    private var before = SIMD4<Double>()
    /// How much larger than the island the black shape is: on every side, for the words on its left and right, and for the words below.
    private var grow = Spring()
    private var broad = Spring()
    private var tall = Spring()
    private var said = 0.0
    /// The stars in a speed test: how far they have flown, how fast they fly, their light, which way they flew, and the last tick you felt.
    private var flow = 0.0
    private var pace = 0.0
    private var glow = 0.0
    private var way = 0.0
    private var testing = false
    private var notch = 0
    private var ticked = 0.0
    private var past = 0.0
    /// What stood in it has to be gone before it closes, so it waits for that.
    private var kept: Need?
    private var keep = 0.0

    static func soft(_ x: Double) -> Double { let x = min(1, max(0, x)); return x * x * (3 - 2 * x) }
    /// How far down the sky reaches: the empty strip above the page goes first, so there is room for the galaxy early.
    static func edge(_ y: Double, top: Double) -> Double { y <= 0 ? 0 : y + max(0, top - 12) * soft(y / 46) }
    /// Half as wide as the black shape gets for words of this width.
    static func half(_ words: Double) -> Double { words / 2 + 24 }
    /// The corners of the page while it is pulled down.
    static func corner(_ y: Double) -> Double { 36 * soft(y / 34) }

    func touch() { if !touched { touched = true; Feel.touch(0.4); wake?() } }
    func leave() { if touched { touched = false; wake?() } }

    // MARK: One step

    func step(_ now: Double, _ t: Tab, _ on: Bool, _ room: Room, _ need: Need? = nil, _ test: Rush? = nil) -> Picture {
        let dt = last == 0 || now - last > 0.2 || now < last ? 0.008 : now - last, calm = Motion.calm, real = room.island != nil; last = now
        func near(_ x: inout Double, _ to: Double, _ quick: Double) { x += (to - x) * (1 - exp(-dt * quick)) }
        if tab != t.id { tab = t.id; long = 0; light = 0; wait = 0; flash = 0; over = -1; go = -1; gathered = 0; locked = 0; stars = 0 }

        // The page under your finger. The galaxy follows it exactly, and turns faster the further its stars have come in.
        if t.spun, go < 0 { go = 0 }; if go >= 0 { go += dt }
        // You pull again while the page from before is still loading.
        if go >= 0, !t.spun, t.pulling, !t.returning { go = -1; over = -1 }
        let pulling = t.pulling && go < 0, sky = t.pulling, y = sky ? t.depth : 0, p = y / Tab.need, edge = Self.edge(y, top: room.top)
        if pulling { gathered = calm ? 0 : min(1, p); stars = calm ? Self.soft(p) : 1 } else if go >= 0 { near(&stars, 0, 6) } else { gathered = 0; stars = 0 }
        near(&locked, t.armed && pulling || go >= 0 ? 1 : 0, 20)
        near(&spin, calm || !sky ? 0 : 0.35 + 3.1 * gathered * gathered + 5.5 * locked + 1.2 * max(0, min(1, p - 1)), 9); turned += spin * dt

        // The line. A page that is there right away doesn't get one. After a pull it is there already, and gets shorter until it chases itself.
        let loading = on && t.loading; wait = loading ? wait + dt : 0
        if let test { run(test, now, dt, calm) } else if pulling {
            // It closes from the bottom up when you have pulled far enough. A line that was still running goes away first.
            over = -1; flash *= exp(-dt * 6); let closes = calm || t.armed
            if closes, even < 1 { even = 1; if light < 0.5 { long = 0; light = 0 } }
            if closes { near(&long, calm ? min(1, p) : 1, calm ? 40 : 21); if long > 0.985, t.armed { long = 1 }; near(&light, calm ? Self.soft(p) : 1, 26); if locked < 0.6, !calm { flash = max(flash, 0.8) } } else { near(&light, 0, 13); near(&long, 0, even == 1 ? 12 : 0); if light < 0.03 { long = 0; even = 0 } }
            if even == 1 { head = 0.5 + long / 2 }
        } else {
            flash *= exp(-dt * 5)
            let shown = go >= 0 || light > 0 || wait > 0.16
            if (real || go >= 0), shown, over < 0, loading || go >= 0 && go < 0.65 {
                let much = min(1, max(t.progress, 0.05))
                if calm { if go < 0 { near(&long, much, 6); head = long } } else { near(&long, go >= 0 ? 0.30 + 0.55 * much * Self.soft(go / 1.2) : 0.10 + 0.78 * much, go >= 0 ? 5.5 : 4.5); head += dt * (0.62 + (go >= 0 ? 1.35 * exp(-go * 2.6) : 0)) }
                near(&light, 1, 12)
            } else if light > 0.004 || go >= 0 {
                // Done: its head catches its tail, and it lights up once. Stopped halfway, it just goes away.
                if over < 0 {
                    if on, t.progress > 0.99 || go >= 0 {
                        head += dt * (calm ? 0 : 0.9); near(&long, 1, 11); long = min(1, long + dt * 0.35); if calm { head = long }
                        if long >= 0.992 { long = 1; over = 0; flash = 1; if go >= 0 { Feel.closed() } }
                    } else { over = 0 }
                }
                if over >= 0 { over += dt; head += dt * (calm ? 0 : 0.35); if over > 0.12 { near(&light, 0, 7) }; if loading, over > 0.35, go < 0 || go > 1.2 { over = -1; long = 0; light = 0; wait = 0; go = -1; if t.spun { Task { t.spun = false } } } }
            }
        }

        if !pulling { near(&even, 0, 7) }
        if test == nil { if testing { testing = false; way = 0; over = 0; notch = 0 }; near(&glow, 0, 14); near(&pace, 0, 5); flow += pace * dt }

        // The black shape, with room for what stands in it.
        if let need { kept = need; keep = 0 } else if kept != nil { keep += dt; if keep > 0.07 || calm { kept = nil } }
        let need = need ?? kept, says = need != nil && (test != nil || !sky), high = (need?.tall ?? 0) * (1 - 0.30 * squeeze), side = says ? max(16, (need?.half ?? 0) - Double(room.island?.width ?? 0) / 2) * (1 - 0.16 * squeeze) : 0
        let lit = test != nil || light > 0.02 && over < 0.3
        if calm { grow = Spring(x: lit || sky ? 4 : 0); if says || said < 0.02 { broad = Spring(x: side); tall = Spring(x: says ? high : 0) } }
        else { grow.to((test != nil ? 3 : lit || sky && gathered > 0.12 ? 4 : 0) + (touched ? test != nil ? 2 : 3.5 : 0), dt, touched ? 0.22 : 0.34); broad.to(side, dt, says ? 0.42 : 0.36); tall.to(says ? high : 0, dt, says ? test != nil ? 0.48 : 0.42 : 0.36) }
        near(&said, says && (calm || tall.x > high * 0.6) ? 1 : 0, says ? 11 : 26)

        let gone = !loading && !sky && !touched && need == nil && test == nil && glow < 0.01 && go < 0 && light < 0.01 && said < 0.02 && grow.still(0) && broad.still(0) && tall.still(0)
        // After a pull everything waits here until the light is out.
        if go >= 0, !sky, over > 0.3, light < 0.02 { go = -1; if t.spun { Task { t.spun = false } } }
        if gone { light = 0; long = 0; over = -1; flash = 0; locked = 0; stars = 0; spin = 0; said = 0; glow = 0; pace = 0; grow = Spring(); broad = Spring(); tall = Spring(); before = SIMD4() }
        busy = !gone
        guard !gone else { return Picture() }

        var f = Picture(); f.on = true; f.island = real
        func four(_ v: SIMD4<Double>) -> SIMD4<Float> { SIMD4<Float>(v) }
        if let i = room.island {
            let h = SIMD2(Double(i.width) / 2 + grow.x + broad.x, Double(i.height) / 2 + grow.x + tall.x / 2)
            f.body = four([Double(i.midX), Double(i.midY) + tall.x / 2, h.x, h.y]); f.corner = Float(min(h.y, 18.5 + grow.x + min(24, tall.x * 0.36))); f.black = calm && (says || said > 0.02) ? Float(max(said, lit ? 1 : 0)) : 1
            f.pill = four([Double(i.midX), Double(i.midY), Double(i.width) / 2, Double(i.height) / 2]); f.rush = four([flow, flow - pace / 60, glow, 0])
        } else {
            // Without an island the stars gather around a small black hole between the clock and the page.
            let r = 5 + 9 * Self.soft(p * 1.4); f.body = four([Double(room.size.width) / 2, edge - 34 + 0.1 * max(0, y - Tab.need), r, r]); f.corner = Float(r)
        }
        f.clock = Float(room.island?.midY ?? (room.top > 40 ? room.top - 19 : 0)); f.edge = Float(edge); f.even = Float(even); f.line = four([head.truncatingRemainder(dividingBy: 1), long, light, flash])
        // What moves is drawn as long as it moves in a sixtieth of a second, however fast the screen is.
        let a = SIMD4(gathered, locked, turned, stars), k = min(1.6, (1 / 60.0) / max(dt, 0.004)); f.now = four(a); f.was = before.w > 0 && !calm ? four(a - (a - before) * k) : f.now; before = a
        return f
    }

    /// A speed test. The faster your connection, the faster the stars fly and the line runs. When it is done, the line closes.
    private func run(_ t: Rush, _ now: Double, _ dt: Double, _ calm: Bool) {
        func near(_ x: inout Double, _ to: Double, _ quick: Double) { x += (to - x) * (1 - exp(-dt * quick)) }
        if !testing || way == 0 && t.way != 0 { testing = true; way = t.way; down.reset(); up.reset(); past = -1; go = -1; over = -1; even = 0; if light < 0.05 { long = 0; head = 0 } }
        if t.way != way { if t.way != 0 || past < 0 { flash = max(flash, 0.75); if t.way != 0 { Feel.locked() } }; way = t.way }
        down.follow(t.down, dt, calm); up.follow(t.up, dt, calm)
        let fast = t.way == 0 ? 0 : t.hurry
        near(&pace, calm ? 0 : t.way == 0 ? -0.035 : -t.way * (0.10 + 0.42 * fast), t.way == 0 ? 2.2 : 3.2); flow += pace * dt
        near(&glow, calm ? 0 : t.way == 0 ? 0 : 1, t.way == 0 ? 1.3 : 3.5); flash *= exp(-dt * (t.way == 0 ? 3.2 : 5))
        if t.way != 0 {
            near(&long, 0.16 + 0.15 * fast, 3); near(&light, 1, 7); head += dt * (calm ? 0 : 0.20 + 0.27 * fast)
            // Small ticks while it gets faster, like a dial.
            let n = Int(t.hurry * 7); if n > notch, now - ticked > 0.05 { Feel.gather(min(1, t.hurry / 2.6)); ticked = now }; notch = n
        } else if past < 0 {
            near(&long, 1, 7); long = min(1, long + dt * 0.4); head += dt * (calm ? 0 : 0.5); near(&light, 1, 9)
            if long >= 0.992 { long = 1; past = 0; flash = 1; Feel.closed() }
        } else { past += dt; if past > 0.45 { near(&light, 0, 3) } }
    }
}

/// A number that runs after the real one, and only says so when it reads differently.
@Observable final class Digits {
    private(set) var text = "0"
    @ObservationIgnored private var x = 0.0
    func reset() { x = 0; if text != "0" { text = "0" } }
    func follow(_ to: Double, _ dt: Double, _ calm: Bool = false) {
        x = calm ? to : x + (to - x) * (1 - exp(-dt * 5.5)); if abs(x - to) < max(0.004, to * 0.002) { x = to }
        let s = x < 0.01 ? "0" : Speed.number(x); if s != text { text = s }
    }
}
