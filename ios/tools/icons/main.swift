// Draws Aphelion's app icons. Run it with: tools/icons/make.sh
import CoreGraphics
import Foundation
import ImageIO
import simd

let ios = URL(filePath: CommandLine.arguments[1]), test = CommandLine.arguments.count > 2 && CommandLine.arguments[2] != "-" ? URL(filePath: CommandLine.arguments[2]) : nil, only = CommandLine.arguments.dropFirst(3)
let assets = ios.appending(path: "App/Resources/Assets.xcassets"), telescope = Telescope(ios)
let white = hex(0xF7F8F8), night = hex(0x08090A)

func galaxy(_ t: Tone) -> Canvas {
    let c = Canvas(); telescope.look(t, into: c) { $0.above = 0.80; $0.around = 0.85; $0.roll = -0.62; $0.far = 190; $0.zoom = 0.86; $0.stars = 0.16; $0.gas = 1.15; $0.sky = 0.6 }
    c.bloom(14, 0.35, from: 0.55); return c
}

func light() -> Canvas {
    let c = Canvas(), r = Ring()
    c.each { p, _ in let bg = mix(hex(0xFCFCFD), hex(0xDDE0E6), smooth(0, 1024, p.y * 0.85 + p.x * 0.15)), o = r.at(p), low = r.at(p - V2(0, 16)), shade = 0.16 * smooth(-46, 26, low.d); return mix(bg * (1 - shade), mix(hex(0x2A2C31), hex(0x07080A), smooth(170, 800, p.y)), smooth(-0.6, 0.6, o.d)) }
    return c
}

/// The logo is what the moon leaves of the sun.
func eclipse() -> Canvas {
    let c = Canvas(), r = Ring(size: 560)
    c.each { p, _ in
        let o = r.at(p), up = clamp(cos(o.a + 0.80) * 0.5 + 0.5), far = max(0, o.outside), a = o.a / (2 * .pi) * 26
        let ray = 0.55 + 0.9 * powf(noise(V2(a, far * 0.004 + 3), 7) * 0.6 + noise(V2(a * 2.6, far * 0.009), 11) * 0.4, 1.6), strong = 0.10 + 1.25 * powf(up, 2.2)
        var l = V3(0, 0, 0)
        let near: Float = 0.42 * exp(-far / 16), streaks: Float = 0.25 * ray * exp(-far / 90), wide: Float = 0.045 * exp(-far / 240)
        l += mix(hex(0xFFE9C8), hex(0x8FB6FF), smooth(20, 260, far)) * (strong * (near + streaks + wide))
        let body = smooth(-0.6, 0.6, o.d)
        // On the ring itself the light comes from the outer edge and dies on its way in.
        let edge = o.t < 0 ? 0 : exp(-max(0, -o.outside) / (6 + 74 * powf(up, 1.5)))
        let lit: V3 = hex(0xFFF3DF) * (edge * (0.34 + 1.05 * up)) + hex(0xBFD2FF) * 0.020
        l = l * (1 - body) + lit * body
        if o.t < 0.5 { l *= smooth(4, -1, o.inside) }
        return l + night * 0.6
    }
    let s = r.spot(-0.80, 0.985); c.glow(s, 20, V3(3, 2.8, 2.5), hard: 1.5); c.glow(s, 66, V3(0.55, 0.44, 0.30)); c.glow(s, 210, V3(0.07, 0.075, 0.10))
    c.bloom(20, 0.20); return c
}

func nebula() -> Canvas {
    let c = Canvas(), r = Ring()
    c.each { p, _ in
        let q = p / 1024 * 1.9, w = V2(cloud(q + 1.7, 3), cloud(q + 9.2, 13)) - 0.5, n = cloud(q * 1.15 + w * 2.0 + 2, 43, 7), m = cloud(q * 0.9 + w * 1.5 + 31, 53, 5), dust = smooth(0.50, 0.68, cloud(q * 1.6 + w * 2.2 + 60, 63, 7))
        // One big cloud from the lower left to the upper right, dark around it.
        let along = (p.x - p.y) * 0.7071, across = (p.x + p.y - 1024) * 0.7071 + 90 * (n - 0.5) * 2, lit = exp(-powf(across / 300, 2)) * exp(-powf((along - 40) / 560, 2)), thick = smooth(0.26, 0.74, n)
        var l = hex(0x070718) + hex(0x2A1C74) * (0.55 * exp(-powf(across / 520, 2)))
        l += hex(0x5B2BC4) * (1.25 * lit * thick); l += hex(0xE23A8E) * (1.9 * lit * powf(thick, 2.2) * smooth(0.36, 0.62, m)); l += hex(0x1E9FC9) * (0.95 * lit * thick * smooth(0.56, 0.36, m)); l += hex(0xFFB98A) * (1.5 * lit * lit * powf(thick, 4))
        l *= 1 - 0.72 * dust; return l
    }
    for i in 0..<360 { let p = V2(dice(i, 1, 90), dice(i, 2, 90)) * 1024, b = powf(dice(i, 3, 90), 9); c.glow(p, 1.3 + 2.8 * b, mix(V3(1, 0.86, 0.8), V3(0.75, 0.86, 1), dice(i, 4, 90)) * (0.18 + 2.2 * b), hard: 0.3) }
    c.bloom(16, 0.30, from: 0.55)
    c.each { p, was in let o = r.at(p), s = r.at(p - V2(0, 10)); return mix(was * (1 - 0.38 * smooth(-60, 20, s.d)), white, smooth(-0.6, 0.6, o.d)) }
    return c
}

func chrome() -> Canvas {
    let c = Canvas(), r = Ring(size: 640)
    /// What is reflected: a dark studio with a bright ceiling, a sharp horizon and two lamps.
    @Sendable func room(_ d: V3) -> V3 {
        let y = d.y + 0.16 + 0.10 * sin(d.x * 2.6 + 0.6)
        let sky = mix(hex(0xFFFFFF), hex(0x6C7686), smooth(0.05, 0.98, y)), ground = mix(hex(0x0A0B0F), hex(0xC9D0DB), powf(clamp(-y * 1.2), 1.1)); var l = mix(ground, sky, smooth(-0.025, 0.025, y))
        l += V3(1, 1, 1) * (0.9 * smooth(0.16, 0.02, abs(y - 0.80))); l += hex(0xFFB98A) * (0.30 * powf(clamp(d.x), 3)); l += hex(0x7FB2FF) * (0.34 * powf(clamp(-d.x), 3)); return l
    }
    c.each { p, _ in
        let o = r.at(p), low = r.at(p - V2(10, 34)); var l = mix(hex(0x2B2F38), hex(0x07080B), smooth(60, 860, simd_length(p - V2(420, 280)))); l *= 1 - 0.80 * smooth(-90, 40, low.d)
        let t = 2 * clamp(o.t) - 1, k = sign(t) * powf(abs(t), 1.12) * 0.985, z = sqrt(max(0.0004, 1 - k * k)), n = simd_normalize(V3(o.out.x * k, -o.out.y * k, z)), f = simd_reflect(V3(0, 0, -1), n)
        return mix(l, room(f), smooth(-0.7, 0.7, o.d))
    }
    c.bloom(9, 0.30, from: 0.95); return c
}

func christmas() -> Canvas {
    let c = Canvas(), r = Ring(size: 600)
    c.each { p, _ in mix(hex(0x16324A), hex(0x050B14), smooth(80, 860, simd_length(p - V2(512, 430)))) }
    for i in 0..<90 { let p = V2(dice(i, 1, 7), dice(i, 2, 7)) * 1024, s = dice(i, 3, 7); c.glow(p, 3 + 13 * s * s, V3(0.75, 0.86, 1) * (0.30 - 0.22 * s)) }
    c.each { p, was in was * (1 - 0.55 * smooth(-80, 30, r.at(p - V2(0, 26)).d)) }
    // A wreath: thousands of needles, the dark ones first.
    c.lines({ g in g.setLineCap(.round)
        for i in 0..<15000 {
            let k = Float(i) / 15000, a = dice(i, 1, 21) * 2 * .pi, t = 0.10 + 0.80 * dice(i, 2, 21), p = r.spot(a, t), o = r.at(p), along = V2(-o.out.y, o.out.x), turn = (t - 0.5) * 2.1 + (dice(i, 3, 21) - 0.5) * 1.5, d = along * cos(turn) + o.out * sin(turn), l = (15 + 21 * dice(i, 4, 21)) * (0.62 + 0.55 * min(1, o.wide / 120)), q = p + d * l
            let round = sqrt(max(0, 1 - powf(2 * t - 1, 2))), up = clamp(0.5 - 0.5 * (o.out.y * (2 * t - 1)) * -1 - 0.0), shine = 0.10 + 0.90 * k * (0.35 + 0.65 * round), green = mix(hex(0x06281A), mix(hex(0x1F7A45), hex(0x5DB56A), dice(i, 5, 21) * 0.7), shine * (0.55 + 0.45 * (1 - up)))
            g.setStrokeColor(CGColor(colorSpace: CGColorSpace(name: CGColorSpace.linearSRGB)!, components: [CGFloat(green.x), CGFloat(green.y), CGFloat(green.z), 1])!); g.setLineWidth(2.6); g.move(to: CGPoint(x: CGFloat(p.x), y: CGFloat(p.y))); g.addLine(to: CGPoint(x: CGFloat(q.x), y: CGFloat(q.y))); g.strokePath()
        }
        // Snow that has settled on top.
        for i in 0..<5200 { let a = dice(i, 1, 31) * 2 * .pi, inner = i % 3 == 0, t: Float = inner ? 0.02 + 0.22 * dice(i, 2, 31) : 0.76 + 0.28 * dice(i, 2, 31), p = r.spot(a, t), o = r.at(p), top = inner ? o.out.y : -o.out.y; guard top > 0.30 + 0.45 * dice(i, 3, 31) else { continue }; let s = CGFloat(1.8 + 3.6 * dice(i, 4, 31)); g.setFillColor(CGColor(colorSpace: CGColorSpace(name: CGColorSpace.linearSRGB)!, components: [0.80, 0.88, 0.97, 0.95])!); g.fillEllipse(in: CGRect(x: CGFloat(p.x) - s, y: CGFloat(p.y) - s, width: 2 * s, height: 2 * s)) }
    })
    func ball(_ p: V2, _ s: Float, _ k: V3) { c.lines({ g in let m = CGPoint(x: CGFloat(p.x), y: CGFloat(p.y)), rgb = CGColorSpace(name: CGColorSpace.linearSRGB)!, col = { (v: V3, a: CGFloat) in CGColor(colorSpace: rgb, components: [CGFloat(v.x), CGFloat(v.y), CGFloat(v.z), a])! }; g.setFillColor(col(V3(0, 0.01, 0.01), 0.45)); g.fillEllipse(in: CGRect(x: m.x - CGFloat(s) * 1.05, y: m.y - CGFloat(s) * 0.85, width: CGFloat(s) * 2.1, height: CGFloat(s) * 2.1)); g.addEllipse(in: CGRect(x: m.x - CGFloat(s), y: m.y - CGFloat(s), width: CGFloat(2 * s), height: CGFloat(2 * s))); g.clip(); g.drawRadialGradient(CGGradient(colorsSpace: rgb, colors: [col(mix(k, V3(1, 1, 1), 0.75), 1), col(k * 1.1, 1), col(k * 0.16, 1)] as CFArray, locations: [0, 0.28, 1])!, startCenter: CGPoint(x: m.x - CGFloat(s) * 0.34, y: m.y - CGFloat(s) * 0.38), startRadius: 0, endCenter: m, endRadius: CGFloat(s) * 1.12, options: .drawsAfterEndLocation) }) }
    let balls: [(Float, Float, Float)] = [(0.95, 0.52, 30), (1.12, 0.40, 22), (-2.35, 0.5, 21), (-2.62, 0.55, 16), (-0.42, 0.62, 34), (-0.60, 0.30, 24), (2.55, 0.5, 15)]
    for (a, t, s) in balls { ball(r.spot(a, t), s, hex(0xC4142B)) }
    for i in 0..<30 { let a = (Float(i) + 0.6 * dice(i, 1, 41)) / 30 * 2 * .pi, p = r.spot(a, 0.22 + 0.56 * dice(i, 2, 41)); guard balls.allSatisfy({ simd_length(r.spot($0.0, $0.1) - p) > $0.2 + 12 }) else { continue }; c.glow(p, 5.5, V3(5, 3.6, 1.7), hard: 1); c.glow(p, 27, V3(0.60, 0.36, 0.12)) }
    c.bloom(8, 0.35, from: 0.9); return c
}

func newYear() -> Canvas {
    let c = Canvas(), r = Ring(size: 590)
    c.each { p, _ in mix(hex(0x171433), hex(0x04040B), smooth(60, 900, simd_length(p - V2(560, 420)))) }
    func burst(_ m: V2, _ size: Float, _ k: V3, _ seed: Int, _ power: Float) {
        for i in 0..<150 {
            // Some of them fly towards you, so they look shorter.
            let a = dice(i, 1, seed) * 2 * .pi, l = size * sqrt(1 - powf(dice(i, 2, seed), 2)), d = V2(cos(a), sin(a)), fall = 0.16 * size * (0.7 + 0.6 * dice(i, 3, seed)), start = 0.30 + 0.35 * dice(i, 4, seed), n = max(8, Int(l * (1 - start) / 1.6))
            for j in 0...n { let f = start + (1 - start) * Float(j) / Float(n), g = (f - start) / (1 - start), p = m + d * l * (1.35 * f - 0.35 * f * f) + V2(0, fall * f * f); c.glow(p, 1.5 + 0.9 * g, mix(k, V3(1.2, 1.1, 1.0), 0.55 * g * g) * (power * 0.42 * g * g)) }
            c.glow(m + d * l + V2(0, fall), 3.2, (k * 0.5 + 0.7) * power * (0.8 + 1.6 * dice(i, 5, seed)), hard: 0.5)
        }
        c.glow(m, size * 0.9, k * power * 0.035)
    }
    burst(V2(236, 236), 222, V3(0.30, 0.62, 1.5), 51, 1); burst(V2(800, 790), 236, V3(1.5, 0.30, 0.66), 52, 0.95); burst(V2(842, 176), 120, V3(0.95, 0.55, 1.5), 53, 0.6)
    // The ring is a sparkler: glowing metal, and sparks that fly off it.
    c.each { p, was in let o = r.at(p); return was * (1 - 0.78 * smooth(-70, 20, o.d)) }
    c.lines({ g in g.setLineCap(.round); let rgb = CGColorSpace(name: CGColorSpace.linearSRGB)!
        for i in 0..<2600 { let a = dice(i, 1, 61) * 2 * .pi, out = i % 4 != 0, p = r.spot(a, out ? 0.97 : 0.03), o = r.at(p), w = o.wide / 130, turn = (dice(i, 2, 61) - 0.5) * 1.9, n = out ? o.out : -o.out, d = n * cos(turn) + V2(-n.y, n.x) * sin(turn), far = (8 + 92 * powf(dice(i, 3, 61), 3)) * (0.5 + 0.6 * min(1.4, w)), s = p + d * far * 0.35, e = p + d * far, hot = dice(i, 4, 61), k = mix(V3(1, 0.50, 0.12), V3(1, 0.88, 0.60), hot); g.setStrokeColor(CGColor(colorSpace: rgb, components: [CGFloat(k.x), CGFloat(k.y), CGFloat(k.z), CGFloat(0.25 + 0.7 * hot)])!); g.setLineWidth(CGFloat(1.2 + 1.6 * hot)); g.move(to: CGPoint(x: CGFloat(s.x), y: CGFloat(s.y))); g.addLine(to: CGPoint(x: CGFloat(e.x), y: CGFloat(e.y))); g.strokePath() } }, over: false)
    c.each { p, was in let o = r.at(p), t = 2 * clamp(o.t) - 1, z = sqrt(max(0, 1 - t * t)), grain = noise(p / 5, 81) * 0.5 + noise(p / 2.2, 82) * 0.5, top = clamp(0.5 - 0.5 * o.out.y * t), hot = clamp(0.22 + 0.62 * z * (0.45 + 0.75 * top) + 0.5 * powf(grain, 6)); let m = mix(mix(hex(0x7A3A08), hex(0xF2A431), smooth(0.1, 0.6, hot)), hex(0xFFF4D6), smooth(0.55, 1.0, hot)) * (0.85 + 0.5 * z); return mix(was + V3(1, 0.55, 0.16) * 0.42 * exp(-max(0, -o.d) / 24), m, smooth(-0.7, 0.7, o.d)) }
    c.bloom(12, 0.42, from: 0.62); return c
}

func summer() -> Canvas {
    let c = Canvas(), r = Ring(size: 560, middle: V2(512, 500)), line: Float = 690
    @Sendable func sky(_ y: Float) -> V3 { let s: [(Float, V3)] = [(0, hex(0x2B2A86)), (210, hex(0x7A2E9E)), (400, hex(0xE8447E)), (560, hex(0xFF8350)), (690, hex(0xFFD07A)), (1024, hex(0xFFD07A))]; for i in 1..<s.count where y <= s[i].0 { return mix(s[i - 1].1, s[i].1, smooth(s[i - 1].0, s[i].0, y)) }; return s.last!.1 }
    c.each { p, _ in
        let sun = V2(512, line - 30)
        if p.y < line { let h = abs(p.y - 470 - 26 * noise(V2(p.x / 190, 3), 5)), band = powf(cloud(V2(p.x / 330, p.y / 46), 91), 2) * smooth(210, 0, h); return sky(p.y) + hex(0xFFC27A) * (0.55 * exp(-simd_length(p - sun) / 150)) + hex(0xFFB0A0) * band * 0.55 }
        // Water: the sky upside down, broken by small waves.
        let d = p.y - line, k = 1 + d / 40, w = noise(V2(p.x / (26 * k), d * 1.6 / k + 9), 95) - 0.5, y = line - d * 0.95 + w * 130 * (0.35 + d / 260); var l = mix(sky(max(0, y)), hex(0x2A1F6B), 0.30 + 0.38 * smooth(0, 334, d)) * 0.86
        let path = exp(-powf((p.x - 512 + w * 90) / (46 + d * 0.42), 2)); l += hex(0xFFE2A8) * (path * smooth(0.02, 0.22, w + 0.06) * 1.0); return l
    }
    c.each { p, was in let o = r.at(p), f = max(0, -o.d); return mix(was + hex(0xFFE0B0) * (0.42 * exp(-f / 30) + 0.12 * exp(-f / 110)), mix(hex(0xFFFFFF), hex(0xFFF0CF), smooth(240, 800, p.y)), smooth(-0.6, 0.6, o.d)) }
    c.bloom(14, 0.18, from: 0.9); return c
}

func halloween() -> Canvas {
    let c = Canvas(), r = Ring(size: 600)
    c.each { p, _ in
        var l = mix(hex(0x2A0F3F), hex(0x07040D), smooth(120, 860, simd_length(p - V2(540, 420)))), o = r.at(p); _ = o
        // The moon stands in the hole of the ring.
        let m = r.hole, d = simd_length(p - m), moon = smooth(152, 150.5, d), q = (p - m) / 150, sea = smooth(0.46, 0.66, cloud(q * 1.7 + 7, 101)), z = sqrt(max(0, 1 - min(1, simd_dot(q, q)))); l = mix(l + hex(0xFFB45A) * (0.42 * exp(-max(0, d - 150) / 55)), hex(0xFFDFA2) * (0.72 + 0.34 * z) * (1 - 0.34 * sea), moon); o = r.at(p); return l
    }
    c.each { p, was in let o = r.at(p), t = 2 * clamp(o.t) - 1, z = sqrt(max(0, 1 - t * t)), f = max(0, -o.d), body = mix(mix(hex(0xB83200), hex(0xFF7A14), z), hex(0xFFC45C), smooth(0.35, 1.2, z * (0.72 - 0.55 * o.out.y * t))); return mix(was + hex(0xFF6A10) * (0.34 * exp(-f / 26) + 0.08 * exp(-f / 120)), body, smooth(-0.7, 0.7, o.d)) }
    // Fog along the ground.
    c.each { p, was in let f = smooth(640, 1010, p.y + 120 * (cloud(V2(p.x / 260, p.y / 120), 111) - 0.5)) * cloud(V2(p.x / 210 + 5, p.y / 80), 121); return mix(was, hex(0x7B4BA6) * 0.8, 0.85 * f) }
    func bat(_ m: CGPoint, _ s: CGFloat, _ a: CGFloat) { c.lines({ g in g.translateBy(x: m.x, y: m.y); g.rotate(by: a); g.scaleBy(x: s, y: s); g.setFillColor(CGColor(colorSpace: CGColorSpace(name: CGColorSpace.linearSRGB)!, components: [0.006, 0.003, 0.012, 1])!)
        for k in [1.0, -1.0] as [CGFloat] { g.saveGState(); g.scaleBy(x: k, y: 1); let p = CGMutablePath(); p.move(to: CGPoint(x: 0, y: -4)); p.addLine(to: CGPoint(x: 2.2, y: -10)); p.addLine(to: CGPoint(x: 5.5, y: -4)); p.addCurve(to: CGPoint(x: 26, y: -15), control1: CGPoint(x: 11, y: -5), control2: CGPoint(x: 17, y: -8)); p.addCurve(to: CGPoint(x: 52, y: -2), control1: CGPoint(x: 37, y: -15), control2: CGPoint(x: 47, y: -10)); p.addCurve(to: CGPoint(x: 34, y: 4), control1: CGPoint(x: 45, y: -3), control2: CGPoint(x: 38, y: -2)); p.addCurve(to: CGPoint(x: 17, y: 8), control1: CGPoint(x: 28, y: -1), control2: CGPoint(x: 20, y: 1)); p.addCurve(to: CGPoint(x: 0, y: 14), control1: CGPoint(x: 11, y: 3), control2: CGPoint(x: 4, y: 7)); p.closeSubpath(); g.addPath(p); g.fillPath(); g.restoreGState() } }) }
    bat(CGPoint(x: 452, y: 470), 2.0, -0.16); bat(CGPoint(x: 246, y: 236), 1.7, 0.22); bat(CGPoint(x: 598, y: 622), 1.15, 0.12); bat(CGPoint(x: 820, y: 822), 1.25, -0.22)
    c.bloom(14, 0.22, from: 0.7); return c
}

// MARK: Into the app

var all: [(String, () -> Canvas)] = Tone.allCases.map { t in ("Galaxy-\(t.rawValue)", { galaxy(t) }) }
all += [("Light", light), ("Eclipse", eclipse), ("Nebula", nebula), ("Chrome", chrome), ("Christmas", christmas), ("NewYear", newYear), ("Summer", summer), ("Halloween", halloween)]
/// With dark icons on the home screen iOS darkens bright pictures, unless they say that they stay as they are. The dark ones it leaves alone.
let bright = ["Light", "Summer"]
let info = "\"info\":{\"author\":\"xcode\",\"version\":1}"
func small(_ name: String, _ i: CGImage) {
    // In the app they show at 64 points, so 192 is enough.
    let g = CGContext(data: nil, width: 216, height: 216, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!; g.interpolationQuality = .high; g.draw(i, in: CGRect(x: 0, y: 0, width: 216, height: 216))
    let dir = assets.appending(path: "Icon-\(name).imageset"); save(g.makeImage()!, dir.appending(path: "icon.png")); try! "{\"images\":[{\"filename\":\"icon.png\",\"idiom\":\"universal\",\"scale\":\"3x\"}],\(info)}\n".write(to: dir.appending(path: "Contents.json"), atomically: true, encoding: .utf8)
}
for (name, draw) in all where only.isEmpty || only.contains(name) {
    let i = draw().image()
    guard test == nil else { save(i, test!.appending(path: "\(name).png")); continue }
    let dir = assets.appending(path: "\(name).appiconset"); save(i, dir.appending(path: "icon.png"))
    try? FileManager.default.removeItem(at: dir.appending(path: "icon-tinted.png")); try! FileManager.default.copyItem(at: assets.appending(path: "AppIcon.appiconset/icon-tinted.png"), to: dir.appending(path: "icon-tinted.png"))
    let one = { (f: String, look: String?) in "{\(look.map { "\"appearances\":[{\"appearance\":\"luminosity\",\"value\":\"\($0)\"}]," } ?? "")\"filename\":\"\(f)\",\"idiom\":\"universal\",\"platform\":\"ios\",\"size\":\"1024x1024\"}" }
    try! "{\"images\":[\(one("icon.png", nil)),\(bright.contains(name) ? one("icon.png", "dark") + "," : "")\(one("icon-tinted.png", "tinted"))],\(info)}\n".write(to: dir.appending(path: "Contents.json"), atomically: true, encoding: .utf8)
    small(name, i)
}
if test == nil, only.isEmpty || only.contains("AppIcon"), let s = CGImageSourceCreateWithURL(assets.appending(path: "AppIcon.appiconset/icon.png") as CFURL, nil), let i = CGImageSourceCreateImageAtIndex(s, 0, nil) { small("AppIcon", i) }
