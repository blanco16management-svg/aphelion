import QuartzCore
import simd

/// The stars you add to the galaxy in the first start: they fly from under your finger to a place in an arm. The junk that blocking sweeps away.
/// And the ring that closes when you lock your private tabs.
final class Sparks {
    /// What the graphics chip gets for each one: place, size and glow in pixels, and its light.
    struct Point { var x: Float, y: Float, size: Float, glow: Float, r: Float, g: Float, b: Float, a: Float }
    static let most = 900
    private struct Star { var home: SIMD3<Double>, from: CGPoint, color: SIMD3<Double>, wait: Double, age = 0.0, leaving = -1.0, landed = false, bend: Double }
    private var stars: [String: Star] = [:]
    /// How far the ring is closed, how brightly it shines, and how much light all of this has.
    private var ring = -1.0, pulse = 0.0, shine = 0.0
    var ringShown = false, light = 1.0
    private var lit = 0.0
    /// Called the moment a star lands, with where in the galaxy that is.
    var landed: ((SIMD2<Double>) -> Void)?
    private static let flight = 0.78

    /// A place on an arm for the n-th star, always the same one.
    static func home(_ n: Int) -> SIMD3<Double> {
        let r = 30.0 + Double((n * 29) % 53), arm = Double(n % 2) * .pi + Double((n / 2) % 2) * 0.22, a = arm + 1.85 * log(r / 8); return SIMD3(r * cos(a), 0.6, r * sin(a))
    }
    /// Junk: dull red specks that drift around in it. `rank` says which ones even Standard takes.
    private struct Speck { var home: SIMD3<Double>, rank: Double, phase: Double, shown = 0.0, burn = -1.0 }
    private var junk: [Speck] = []
    /// How much junk may be there: none, or all of it.
    var dirty = 0.0 { didSet { if dirty > 0, junk.isEmpty { var g = SystemRandomNumberGenerator(); junk = (0..<230).map { i in let a = Double.random(in: 0..<2 * .pi, using: &g), r = 16 + 92 * Double.random(in: 0...1, using: &g).squareRoot(); return Speck(home: SIMD3(r * cos(a), .random(in: -5...9, using: &g), r * sin(a)), rank: Double(i) / 230, phase: .random(in: 0...6, using: &g)) } } } }
    private var swept = 0.0, sweeping = -1.0
    /// A wave runs out from the middle and burns this part of it. What it leaves comes back, if it was gone.
    func sweep(_ part: Double) { swept = part; sweeping = 0; for i in junk.indices where junk[i].burn > 0.5 && junk[i].rank >= part { junk[i].burn = -1 } }
    private static let colors: [SIMD3<Double>] = [[1, 0.86, 0.62], [0.68, 0.82, 1], [1, 0.70, 0.74], [0.86, 0.92, 1]]
    func add(_ id: String, _ n: Int, from p: CGPoint, wait: Double = 0) {
        guard stars[id] == nil || stars[id]!.leaving >= 0 else { return }
        stars[id] = Star(home: Self.home(n), from: p, color: Self.colors[n % 4], wait: wait, bend: n % 2 == 0 ? 1 : -1)
    }
    func remove(_ id: String) { if stars[id]?.leaving ?? 0 < 0 { stars[id]!.leaving = 0 } }
    func has(_ id: String) -> Bool { stars[id].map { $0.leaving < 0 } ?? false }
    func place(_ n: Int) -> SIMD2<Double> { let p = Self.home(n); return SIMD2(p.x, p.z) }
    func close() { ring = 0; ringShown = true }
    var isEmpty: Bool { stars.isEmpty && ring < 0 && junk.isEmpty }
    var busy: Bool { !junk.isEmpty || stars.values.contains { !$0.landed || $0.leaving >= 0 } || ring >= 0 && ring < 1.4 || abs(lit - light) > 0.01 && !isEmpty }
    func clear() { stars = [:]; junk = []; dirty = 0; ring = -1; ringShown = false }

    private func mix(_ a: SIMD3<Double>, _ b: SIMD3<Double>, _ t: Double) -> SIMD3<Double> { a + (b - a) * t }
    /// The same star in a galaxy of another color.
    private func toned(_ c: SIMD3<Double>, _ m: simd_double3x3) -> SIMD3<Double> { let q = simd_max(m * c, SIMD3(repeating: 0)); return q / max(q.x, q.y, q.z, 0.001) }
    /// One step in time. Gives back how many there are to draw.
    func step(_ dt: Double, _ g: Galaxy, scale: Double, into out: UnsafeMutablePointer<Point>) -> Int {
        lit += (light - lit) * (1 - exp(-dt * 4)); guard !isEmpty else { return 0 }
        if lit < 0.004, light == 0 { clear(); return 0 }
        var n = 0
        func put(_ p: CGPoint, _ size: Double, _ glow: Double, _ c: SIMD3<Double>, _ a: Double) {
            guard n < Self.most, a > 0.004 else { return }; let a = a * lit
            out[n] = Point(x: Float(Double(p.x) * scale), y: Float(Double(p.y) * scale), size: Float(size * scale), glow: Float(glow * scale), r: Float(c.x), g: Float(c.y), b: Float(c.z), a: Float(a)); n += 1
        }
        let soft = { (x: Double) -> Double in let x = min(1, max(0, x)); return x * x * (3 - 2 * x) }
        if !junk.isEmpty {
            if sweeping >= 0 { sweeping += dt }
            var gone = true
            for i in junk.indices {
                var s = junk[i]; s.phase += dt
                // The wave is where it is in the galaxy itself.
                if s.burn < 0, sweeping >= 0, s.rank < swept, sweeping * 96 > simd_length(s.home), sweeping < 2.5 { s.burn = 0 }
                if s.burn >= 0 { s.burn += dt }
                s.shown += ((dirty > 0 && s.burn < 0 ? 1 : 0) - s.shown) * (1 - exp(-dt * (s.burn >= 0 ? 7 : 3)))
                let flash = s.burn >= 0 && s.burn < 0.7 ? exp(-s.burn * 6) : 0
                if s.shown > 0.01 || flash > 0.02 {
                    let push = s.burn >= 0 ? 1 + 0.35 * soft(s.burn / 0.6) : 1, p = g.spot(SIMD3(s.home.x * push + sin(s.phase * 0.7) * 1.6, s.home.y + cos(s.phase) * 1.4, s.home.z * push)), near = min(1.5, 190 / p.far)
                    put(p.at, (2.7 + 1.6 * flash) * near, (5 + 14 * flash) * near, mix(SIMD3(1, 0.20, 0.13), SIMD3(1, 0.72, 0.42), flash), s.shown * 0.8 + flash); gone = false
                }
                junk[i] = s
            }
            if gone, dirty == 0 { junk = []; sweeping = -1 }
        }
        let tone = Galaxy.tone.matrix
        for (id, var s) in stars {
            let ink = toned(s.color, tone)
            s.age += dt; let t = s.age - s.wait, goal = g.spot(s.home)
            if s.leaving >= 0 { s.leaving += dt; if s.leaving > 0.4 { stars[id] = nil; continue } }
            if t >= 0 {
                let e = t / Self.flight, gone = s.leaving < 0 ? 1 : 1 - soft(s.leaving / 0.4)
                if e >= 1, !s.landed { s.landed = true; landed?(SIMD2(s.home.x, s.home.z)) }
                func at(_ e: Double) -> CGPoint {
                    // Off slowly, quick in the middle, and pulled in by the galaxy at the end.
                    let k = soft(pow(min(1, max(0, e)), 0.92)), dx = Double(goal.at.x - s.from.x), dy = Double(goal.at.y - s.from.y), side = sin(k * .pi) * 0.24 * s.bend
                    return CGPoint(x: Double(s.from.x) + dx * k - dy * side, y: Double(s.from.y) + dy * k + dx * side)
                }
                if e < 1.25 { for j in 1...18 { let b = e - Double(j) * 0.020; if b > 0, b < 1 { let q = Double(j) / 18; put(at(b), 2.6 * (1 - q * 0.7), 1.5, ink, (1 - q) * (1 - q) * 0.6 * gone) } } }
                // It flashes when it lands, and then stays there as a bright star.
                let hit = e >= 1 ? exp(-(t - Self.flight) * 4.5) : 0, near = min(1.5, 170 / goal.far), size = e < 1 ? 3.2 + 2.2 * sin(min(1, e) * .pi) : (3.6 + 4 * hit) * near, twinkle = 0.88 + 0.12 * sin(s.age * 2.3 + s.home.x)
                put(e < 1 ? at(e) : goal.at, size, (11 + 30 * hit) * near, ink, gone * min(1, t * 12) * (e < 1 ? 1 : twinkle))
            }
            stars[id] = s
        }
        if ring >= 0 {
            let was = ring; ring += dt; if was < 0.86, ring >= 0.86 { pulse = 1 }; pulse *= exp(-dt * 2.4)
            shine += ((ringShown ? 1 : 0) - shine) * (1 - exp(-dt * 6)); if !ringShown, shine < 0.01 { ring = -1; return n }
            // It starts at the back, runs around on both sides, and closes in front.
            let k = soft(ring / 0.86) * .pi, count = 520, words = g.seat.words, calm = min(1, g.seat.calm * 1.15)
            for i in 0..<count {
                let a = Double(i) / Double(count) * 2 * .pi - .pi, tip = k - abs(a); guard tip > 0 else { continue }
                let head = ring < 0.95 ? exp(-tip * 9) : 0, p = g.spot(SIMD3(sin(a + .pi) * 106, 0, cos(a + .pi) * 106)), glint = 0.75 + 0.25 * sin(a * 9 + ring * 2)
                // It never runs through the words.
                let under = words.isNull || !(words.minX...words.maxX).contains(p.at.x) ? 1 : 1 - calm * soft((p.at.y - words.minY + 56) / 56)
                put(p.at, 1.25 + 1.5 * head + 0.8 * pulse, 2 + 9 * head + 6 * pulse, [0.90, 0.94, 1], shine * under * min(1, 0.55 * glint + head + 0.6 * pulse))
            }
        }
        return n
    }
}
