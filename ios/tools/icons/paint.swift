import CoreGraphics
import Foundation
import ImageIO
import Metal
import simd

typealias V2 = SIMD2<Float>
typealias V3 = SIMD3<Float>
/// Everything is measured on a square of 1024, and light is added up as real light, not as screen values.
let side = 2048

func mix(_ a: V3, _ b: V3, _ t: Float) -> V3 { a + (b - a) * t }
func clamp(_ x: Float) -> Float { min(1, max(0, x)) }
func smooth(_ a: Float, _ b: Float, _ x: Float) -> Float { let t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t) }
/// A color as you write it on the web, as light.
func hex(_ h: UInt32) -> V3 { let f = { (v: UInt32) in powf(Float(v & 255) / 255, 2.2) }; return V3(f(h >> 16), f(h >> 8), f(h)) }
func dice(_ x: Int, _ y: Int, _ k: Int) -> Float { var n = UInt32(truncatingIfNeeded: x &* 374761393 &+ y &* 668265263 &+ k &* 1274126177); n = (n ^ (n >> 13)) &* 1274126177; n ^= n >> 16; n = n &* 2654435769; return Float((n ^ (n >> 15)) & 0xffffff) / 16777215 }
func noise(_ p: V2, _ k: Int) -> Float { let x = floor(p.x), y = floor(p.y), i = Int(x), j = Int(y); var f = V2(p.x - x, p.y - y); f = f * f * f * (f * (f * 6 - 15) + 10); let a = dice(i, j, k), b = dice(i + 1, j, k), c = dice(i, j + 1, k), d = dice(i + 1, j + 1, k); return a + (b - a) * f.x + (c - a) * f.y + (a - b - c + d) * f.x * f.y }
func cloud(_ p: V2, _ k: Int, _ n: Int = 6) -> Float { var s: Float = 0, w: Float = 0.5, t: Float = 0, q = p; for i in 0..<n { s += noise(q, k + i) * w; t += w; w *= 0.52; q = V2(q.x * 0.825 - q.y * 0.565, q.x * 0.565 + q.y * 0.825) * 2.03 + 3.7 }; return s / t }

/// The logo as distances: how far a place lies inside the ring, how far across it, and which way is out.
struct Ring {
    var size: Float = 599, middle = V2(512, 512)
    private static let table = Mark.ring, hole = Mark.hole
    /// The middle of the hole.
    var hole: V2 { middle + Ring.hole * size }
    func edges(_ a: Float) -> (V2, V2) { var t = a / (2 * .pi) * 256; if t < 0 { t += 256 }; let i = Int(t) & 255, f = t - floor(t), p = Ring.table[i], q = Ring.table[(i + 1) & 255], b = Ring.table[(i + 255) & 255], c = Ring.table[(i + 2) & 255]; let e = p + (q - p) * f, d = (c - b) * (256 / (3 * 2 * .pi)); return (e * size, d * size) }
    /// `d` is above zero inside the ring, `t` is 0 at the inner edge and 1 at the outer, `out` points outwards.
    func at(_ p: V2) -> (d: Float, t: Float, a: Float, out: V2, wide: Float, outside: Float, inside: Float) {
        let q = p - hole, r = max(simd_length(q), 0.01), a = atan2(q.y, q.x), (e, s) = edges(a), ci = 1 / sqrt(1 + powf(s.x / max(r, e.x * 0.7), 2)), co = 1 / sqrt(1 + powf(s.y / r, 2)), i = (r - e.x) * ci, o = (e.y - r) * co, t = (r - e.x) / (e.y - e.x), k = (s.x + (s.y - s.x) * clamp(t)) / r
        return (min(i, o), t, a, simd_normalize(q / r - V2(-q.y, q.x) / r * k), e.y - e.x, -o, -i)
    }
    /// The place across the ring at an angle.
    func spot(_ a: Float, _ t: Float) -> V2 { let (e, _) = edges(a); return hole + V2(cos(a), sin(a)) * (e.x + (e.y - e.x) * t) }
}

/// A picture made of light.
final class Canvas {
    var px = [V3](repeating: V3(0, 0, 0), count: side * side)
    private static let k = Float(1024) / Float(side)
    func each(_ f: @Sendable @escaping (V2, V3) -> V3) {
        px.withUnsafeMutableBufferPointer { b in nonisolated(unsafe) let b = b
            DispatchQueue.concurrentPerform(iterations: side) { y in for x in 0..<side { b[y * side + x] = f(V2((Float(x) + 0.5) * Canvas.k, (Float(y) + 0.5) * Canvas.k), b[y * side + x]) } } }
    }
    /// A soft round light.
    func glow(_ p: V2, _ r: Float, _ c: V3, hard: Float = 0) {
        let q = p / Canvas.k, w = r / Canvas.k * 3; guard q.x > -w, q.y > -w, q.x < Float(side) + w - 1, q.y < Float(side) + w - 1 else { return }
        for y in max(0, Int(q.y - w))...min(side - 1, max(0, Int(q.y + w))) { for x in max(0, Int(q.x - w))...min(side - 1, max(0, Int(q.x + w))) { let d = simd_length(V2(Float(x), Float(y)) - q) * Canvas.k / r; px[y * side + x] += c * (exp(-d * d * 2.2) + hard * smooth(0.36, 0.26, d)) } }
    }
    /// Lines, drawn by CoreGraphics on a layer of their own.
    func lines(_ f: (CGContext) -> Void, over: Bool = true) {
        let g = CGContext(data: nil, width: side, height: side, bitsPerComponent: 16, bytesPerRow: side * 8, space: CGColorSpace(name: CGColorSpace.linearSRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder16Little.rawValue)!
        g.translateBy(x: 0, y: CGFloat(side)); g.scaleBy(x: CGFloat(side) / 1024, y: -CGFloat(side) / 1024); f(g); let d = g.data!.assumingMemoryBound(to: UInt16.self)
        for i in 0..<side * side { let a = Float(d[i * 4 + 3]) / 65535; if a > 0 { let c = V3(Float(d[i * 4]), Float(d[i * 4 + 1]), Float(d[i * 4 + 2])) / 65535; px[i] = over ? px[i] * (1 - a) + c : px[i] + c } }
    }
    /// Light that spills over from the brightest places.
    func bloom(_ radius: Int, _ power: Float, from: Float = 0.7) {
        let n = side / 4; var s = [V3](repeating: V3(0, 0, 0), count: n * n)
        for y in 0..<n { for x in 0..<n { var c = V3(0, 0, 0); for j in 0..<4 { for i in 0..<4 { c += simd_max(px[(y * 4 + j) * side + x * 4 + i] - from, V3(0, 0, 0)) } }; s[y * n + x] = simd_min(c / 16, V3(4, 4, 4)) } }
        for _ in 0..<3 { for flip in [false, true] { var o = s; for a in 0..<n { var sum = V3(0, 0, 0); let at = { (b: Int) in flip ? min(n - 1, max(0, b)) * n + a : a * n + min(n - 1, max(0, b)) }; for b in -radius...radius { sum += s[at(b)] }; for b in 0..<n { o[at(b)] = sum / Float(2 * radius + 1); sum += s[at(b + radius + 1)] - s[at(b - radius)] } }; s = o } }
        for y in 0..<side { for x in 0..<side { let u = max(0, min(Float(n) - 1.001, (Float(x) + 0.5) / 4 - 0.5)), v = max(0, min(Float(n) - 1.001, (Float(y) + 0.5) / 4 - 0.5)), i = Int(u), j = Int(v), f = u - Float(i), g = v - Float(j); px[y * side + x] += (s[j * n + i] * (1 - f) * (1 - g) + s[j * n + i + 1] * f * (1 - g) + s[(j + 1) * n + i] * (1 - f) * g + s[(j + 1) * n + i + 1] * f * g) * power } }
    }
    func image(_ n: Int = 1024) -> CGImage {
        var b = [UInt8](repeating: 255, count: side * side * 4)
        for i in 0..<side * side { let c = px[i], g = dice(i % side, i / side, 5) - 0.5; for k in 0..<3 { b[i * 4 + k] = UInt8(max(0, min(255, powf(clamp(c[k]), 1 / 2.2) * 255 + g + 0.5))) } }
        let rgb = CGColorSpace(name: CGColorSpace.sRGB)!, big = CGContext(data: &b, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4, space: rgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!.makeImage()!
        let g = CGContext(data: nil, width: n, height: n, bitsPerComponent: 8, bytesPerRow: 0, space: rgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!; g.interpolationQuality = .high; g.draw(big, in: CGRect(x: 0, y: 0, width: n, height: n)); return g.makeImage()!
    }
}
func save(_ i: CGImage, _ u: URL, heic: Bool = false) { try! FileManager.default.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true); let d = CGImageDestinationCreateWithURL(u as CFURL, (heic ? "public.heic" : "public.png") as CFString, 1, nil)!; CGImageDestinationAddImage(d, i, heic ? [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary : nil); CGImageDestinationFinalize(d) }

/// The galaxy from the app itself.
final class Telescope {
    let gpu = MTLCreateSystemDefaultDevice()!, queue: MTLCommandQueue, kit: Galaxy.Kit
    init(_ ios: URL) { queue = gpu.makeCommandQueue()!; let app = ios.appending(path: "App"), lib = try! gpu.makeLibrary(source: String(contentsOf: app.appending(path: "Dots/Galaxy.metal"), encoding: .utf8), options: nil); kit = Galaxy.Kit(gpu, queue, lib, stars: try! Data(contentsOf: app.appending(path: "Resources/stars.bin")), fine: true, to: .bgra8Unorm)! }
    func look(_ tone: Tone, into c: Canvas, _ change: (inout Seat) -> Void) {
        // As if the icon were 180 points large, so its stars are as large as in the app.
        let scale = Double(side) / 180, size = CGSize(width: side, height: side), g = Galaxy(); g.tone = tone
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: side, height: side, mipmapped: false); d.usage = [.renderTarget, .shaderRead]; d.storageMode = .shared; let tex = gpu.makeTexture(descriptor: d)!
        var s = Seat(); s.spot = CGPoint(x: 90, y: 90); change(&s); g.goal = s; g.settle(); g.step(1 / 60, calm: false)
        let b = queue.makeCommandBuffer()!; g.gas(kit, b, size: size, scale: scale, part: 6)
        let p = MTLRenderPassDescriptor(), a = p.colorAttachments[0]!; a.texture = tex; a.loadAction = .clear; a.storeAction = .store; a.clearColor = MTLClearColor(red: 5 / 255, green: 6 / 255, blue: 9 / 255, alpha: 1)
        let e = b.makeRenderCommandEncoder(descriptor: p)!; g.draw(kit, e, size: size, scale: scale); e.endEncoding(); b.commit(); b.waitUntilCompleted()
        var o = [UInt8](repeating: 0, count: side * side * 4); tex.getBytes(&o, bytesPerRow: side * 4, from: MTLRegionMake2D(0, 0, side, side), mipmapLevel: 0)
        for i in 0..<side * side { c.px[i] = V3(powf(Float(o[i * 4 + 2]) / 255, 2.2), powf(Float(o[i * 4 + 1]) / 255, 2.2), powf(Float(o[i * 4]) / 255, 2.2)) }
    }
}
