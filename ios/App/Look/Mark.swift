import SwiftUI

/// Aphelion's logo: an orbit, thickest where it is farthest from the sun.
enum Mark {
    static let size: CGFloat = 96
    /// On a square from 0 to 1.
    static let path: Path = {
        let w = "M 844.34 179.66 C 975.58 310.9 933.17 566.08 749.62 749.62 C 566.08 933.17 310.9 975.58 179.66 844.34 C 48.42 713.1 90.83 457.92 274.38 274.38 C 457.92 90.83 713.1 48.42 844.34 179.66 Z M 691.61 332.39 C 604.11 244.9 425.86 281.29 293.47 413.68 C 161.08 546.06 124.69 724.32 212.19 811.81 C 299.68 899.31 477.94 862.92 610.32 730.53 C 742.71 598.14 779.1 419.89 691.61 332.39 Z"
        return Icon.read("! " + w)[0].path.applying(.init(scaleX: 1 / 1024, y: 1 / 1024))
    }()
    /// How far its inner and outer edge are from the middle of the hole, all the way around. Its width and height are one.
    static let ring: [SIMD2<Float>] = {
        let e = edges, m = CGPoint(x: CGFloat(hole.x) + 0.5, y: CGFloat(hole.y) + 0.5)
        func far(_ points: [CGPoint]) -> [Float] {
            var all = points.map { p in (a: atan2(p.y - m.y, p.x - m.x), r: hypot(p.x - m.x, p.y - m.y)) }.sorted { $0.a < $1.a }
            all = [(all.last!.a - 2 * .pi, all.last!.r)] + all + [(all[0].a + 2 * .pi, all[0].r)]
            return (0..<256).map { i in var a = CGFloat(i) / 256 * 2 * .pi; if a > .pi { a -= 2 * .pi }; let j = all.firstIndex { $0.a >= a } ?? 1, p = all[max(0, j - 1)], q = all[max(1, j)]; return Float(p.r + (q.r - p.r) * (a - p.a) / max(1e-9, q.a - p.a)) }
        }
        return zip(far(e.inner), far(e.outer)).map { SIMD2($0, $1) }
    }()
    /// The middle of the hole, from the middle of the logo.
    static let hole: SIMD2<Float> = { let p = edges.inner, n = CGFloat(p.count); return [Float(p.map(\.x).reduce(0, +) / n - 0.5), Float(p.map(\.y).reduce(0, +) / n - 0.5)] }()
    private static let edges: (outer: [CGPoint], inner: [CGPoint]) = {
        var lines: [[CGPoint]] = []
        path.forEach { e in switch e {
            case .move(let p): lines.append([p])
            case .curve(let p, let a, let b): let o = lines[lines.count - 1].last!
                for i in 1...48 { let t = CGFloat(i) / 48, u = 1 - t, (w0, w1, w2, w3) = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t); lines[lines.count - 1].append(CGPoint(x: o.x * w0 + a.x * w1 + b.x * w2 + p.x * w3, y: o.y * w0 + a.y * w1 + b.y * w2 + p.y * w3)) }
            default: break } }
        return (lines[0], lines[1])
    }()
}
