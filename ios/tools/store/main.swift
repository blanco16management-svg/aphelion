// Draws the App Store pictures: one galaxy across all of them, and a phone with a real picture of the app in each.
// STYLE=phones or STYLE=open chooses between a phone in the galaxy and the screen itself, without one.
// store all <folder> <w> <h>  ·  store one <n> <out.png> <w> <h>  ·  store sky <out.png> <h>
import AppKit
import Metal
import simd
typealias F2 = SIMD2<Float>; typealias F3 = SIMD3<Float>; typealias F4 = SIMD4<Float>
let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent(), app = here.deletingLastPathComponent().deletingLastPathComponent()

// MARK: what the pictures say and how the phones stand
let env = ProcessInfo.processInfo.environment, open = env["STYLE"] == "open"
struct Panel { let name: String, words: [String], screen: String; var yaw = 0.0, pitch = 0.0, roll = 0.0, x = 0.0, y = -20.0, far = 432.0; /* open: which part of the screen you see, where it lies in the picture and how large */ var from = 0.0, to = 1.0, top = 0.5, size = 1.0 }
let panels = [
    Panel(name: "1-home", words: ["A calm", "browser"], screen: "home", from: 0.525, to: 0.985, top: 0.500),
    Panel(name: "2-blocked", words: ["Blocks ads", "and trackers"], screen: "report", from: 0.190, to: 0.548, top: 0.440, size: 1.12),
    Panel(name: "3-handle", words: ["A name of", "your own"], screen: "handle", from: 0.400, to: 0.615, top: 0.520, size: 1.04),
    Panel(name: "4-private", words: ["Lock your", "private tabs"], screen: "private", from: 0.475, to: 0.622, top: 0.560, size: 1.04),
    Panel(name: "5-tabs", words: ["Put tabs", "in groups"], screen: "tabs", from: 0.215, to: 0.548, top: 0.460),
    Panel(name: "6-setup", words: ["Choose", "your galaxy"], screen: "setup", from: 0.613, to: 0.840, top: 0.520, size: 1.18),
]
func set(_ k: String, _ d: [Double]) -> [Double] { env[k]?.split(separator: ",").compactMap { Double($0) } ?? d }
/// Where the galaxy is seen from, what lies in the middle, how much it leans, how close, how far it has turned.
let eyeAt = set("EYE", [12, 44, 112]), lookAt = set("LOOK", [36, -9, 0]), lean = set("LEAN", [-0.17])[0], lens = set("LENS", [0.50])[0], turned = set("TURN", [2.2])[0], power = set("POWER", [1.2, 1.1, 1])

// MARK: the graphics chip
struct U { var eye = F4(), right = F4(), up = F4(), front = F4(), view = F4(), clock = F4(), a = F4(1, 0, 1, 0), b = F4(), c = F4(), d = F4(), zone = F4(0, 0, 1, 1), calm = F4(), tint = F4(), g = F4(), g2 = F4(1, 1, 1, 1) }
struct Pose { var x = F4(), y = F4(), z = F4(), at = F4(), view = F4(), half = F4(), pic = F4() }
struct Star { var x: Float, y: Float, z: Float, r: UInt8, g: UInt8, b: UInt8, a: UInt8 = 255, power: Float }
struct Rand { var s: UInt64; mutating func next() -> Double { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return Double(s % 1_000_003) / 1_000_003 } }
func mix(_ a: Double, _ b: Double, _ k: Double) -> Double { a + (b - a) * k }
let gpu = MTLCreateSystemDefaultDevice()!, queue = gpu.makeCommandQueue()!
let lib = try! gpu.makeLibrary(source: ["../galaxy/space", "../galaxy/galaxy", "phone"].map { try! String(contentsOf: here.appending(path: "\($0).metal"), encoding: .utf8) }.joined(separator: "\n"), options: nil)
func pipe(_ v: String, _ f: String, _ fmt: MTLPixelFormat, add: Bool = false, over: Bool = false) -> MTLRenderPipelineState {
    let p = MTLRenderPipelineDescriptor(), c = p.colorAttachments[0]!; p.vertexFunction = lib.makeFunction(name: v); p.fragmentFunction = lib.makeFunction(name: f); c.pixelFormat = fmt
    if add || over { c.isBlendingEnabled = true; c.sourceRGBBlendFactor = .one; c.sourceAlphaBlendFactor = .one; c.destinationRGBBlendFactor = add ? .one : .oneMinusSourceAlpha; c.destinationAlphaBlendFactor = add ? .one : .oneMinusSourceAlpha }
    return try! gpu.makeRenderPipelineState(descriptor: p)
}
func texture(_ f: MTLPixelFormat, _ w: Int, _ h: Int, mips: Bool = false, shared: Bool = false, _ u: MTLTextureUsage = [.renderTarget, .shaderRead]) -> MTLTexture { let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: f, width: w, height: h, mipmapped: mips); d.usage = u; d.storageMode = shared ? .shared : .private; return gpu.makeTexture(descriptor: d)! }
func run(_ go: (MTLCommandBuffer) -> Void) { let b = queue.makeCommandBuffer()!; go(b); b.commit(); b.waitUntilCompleted(); if let e = b.error { print(e); exit(1) } }
func shrink(_ t: MTLTexture) { run { let e = $0.makeBlitCommandEncoder()!; e.generateMipmaps(for: t); e.endEncoding() } }
func pass(_ b: MTLCommandBuffer, _ to: MTLTexture, clear: MTLClearColor? = nil, _ go: (MTLRenderCommandEncoder) -> Void) { let p = MTLRenderPassDescriptor(), c = p.colorAttachments[0]!; c.texture = to; c.storeAction = .store; if let clear { c.loadAction = .clear; c.clearColor = clear } else { c.loadAction = .load }; let e = b.makeRenderCommandEncoder(descriptor: p)!; go(e); e.endEncoding() }
func full(_ e: MTLRenderCommandEncoder) { e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3) }

// MARK: the galaxy of the launch video: its map, its gas and its stars, here four times as many and finer
let map: MTLTexture = {
    let t = texture(.rgba16Float, 4096, 4096, mips: true, shared: true, [.shaderRead, .shaderWrite]), p = try! gpu.makeComputePipelineState(function: lib.makeFunction(name: "map_make")!)
    run { let e = $0.makeComputeCommandEncoder()!; e.setComputePipelineState(p); e.setTexture(t, index: 0); e.dispatchThreads(MTLSize(width: 4096, height: 4096, depth: 1), threadsPerThreadgroup: MTLSize(width: 32, height: 16, depth: 1)); e.endEncoding() }; shrink(t); return t
}()
let lump: MTLTexture = {
    let d = MTLTextureDescriptor(); d.textureType = .type3D; d.pixelFormat = .r16Float; d.width = 96; d.height = 96; d.depth = 96; d.usage = [.shaderRead, .shaderWrite]; let t = gpu.makeTexture(descriptor: d)!, p = try! gpu.makeComputePipelineState(function: lib.makeFunction(name: "lump_make")!)
    run { let e = $0.makeComputeCommandEncoder()!; e.setComputePipelineState(p); e.setTexture(t, index: 0); e.dispatchThreads(MTLSize(width: 96, height: 96, depth: 96), threadsPerThreadgroup: MTLSize(width: 8, height: 8, depth: 8)); e.endEncoding() }; return t
}()
let many = set("MANY", [4])[0], fine = set("FINE", [1.15])[0]
let suns: [Star] = {
    let n = 1024, reach = 132.0; var px = [Float16](repeating: 0, count: n * n * 4); map.getBytes(&px, bytesPerRow: n * 8, from: MTLRegionMake2D(0, 0, n, n), mipmapLevel: 2)
    var sums = [[Float]](repeating: [Float](repeating: 0, count: n * n), count: 3); for c in 0..<3 { var s = 0.0; for i in 0..<n * n { s += Double(px[i * 4 + c]); sums[c][i] = Float(s) } }
    var r = Rand(s: 5511223344667788), all: [Star] = []; all.reserveCapacity(Int(1_900_000 * many))
    func gauss() -> Double { (-2 * log(max(r.next(), 1e-7))).squareRoot() * cos(6.2831853 * r.next()) }
    func from(_ c: Int) -> (Double, Double) { let want = Float(r.next()) * sums[c][n * n - 1]; var a = 0, b = n * n - 1; while a < b { let m = (a + b) / 2; if sums[c][m] < want { a = m + 1 } else { b = m } }; return (((Double(a % n) + r.next()) / Double(n) * 2 - 1) * reach, ((Double(a / n) + r.next()) / Double(n) * 2 - 1) * reach) }
    func add(_ x: Double, _ y: Double, _ z: Double, _ a: (Double, Double, Double), _ b: (Double, Double, Double), _ base: Double, _ top: Double) { let k = r.next(), p = min(top, base / pow(many, 0.75) * pow(max(r.next(), 1e-5), -0.80)); all.append(Star(x: Float(x), y: Float(y), z: Float(z), r: UInt8(mix(a.0, b.0, k)), g: UInt8(mix(a.1, b.1, k)), b: UInt8(mix(a.2, b.2, k)), power: Float(p))) }
    for _ in 0..<Int(820_000 * many) { let (x, z) = from(0), red = r.next() < 0.05; add(x, gauss() * 0.75, z, red ? (255, 128, 92) : (118, 164, 255), red ? (255, 176, 120) : (214, 228, 255), 0.050, 9) }
    for _ in 0..<Int(620_000 * many) { let (x, z) = from(1); add(x, gauss() * 1.6, z, (255, 190, 128), (255, 232, 204), 0.036, 3.5) }
    for _ in 0..<Int(70_000 * many) { let (x, z) = from(2); add(x, gauss() * 0.6, z, (255, 84, 120), (255, 160, 176), 0.075, 6) }
    for _ in 0..<Int(280_000 * many) { let d = -2.5 * log(max(r.next() * r.next() * r.next(), 1e-9)), up = r.next() * 2 - 1, q = r.next() * 6.2831853, f = (1 - up * up).squareRoot(); add(d * f * cos(q), d * up * 0.66, d * f * sin(q), (255, 168, 92), (255, 226, 184), 0.026, 3) }
    for _ in 0..<Int(30_000 * many) { let d = 12 + 90 * pow(r.next(), 1.6), up = r.next() * 2 - 1, q = r.next() * 6.2831853, f = (1 - up * up).squareRoot(); add(d * f * cos(q), d * up * 0.8, d * f * sin(q), (255, 200, 150), (230, 236, 255), 0.05, 2) }
    return all
}()
/// The whole sky behind all pictures, w by h.
func sky(_ w: Int, _ h: Int) -> MTLTexture {
    let light = texture(.rgba16Float, w, h), out = texture(.rgba16Float, w, h, mips: true), gas = pipe("full_place", "gas_draw", .rgba16Float, add: true), sun = pipe("suns_place", "suns_draw", .rgba16Float, add: true), show = pipe("full_place", "sky_draw", .rgba16Float, add: true), far = pipe("star_place", "dot_draw", .rgba16Float, over: true)
    let at = suns.withUnsafeBytes { gpu.makeBuffer(bytes: $0.baseAddress!, length: $0.count)! }
    var u = U(); let eye = F3(Float(eyeAt[0]), Float(eyeAt[1]), Float(eyeAt[2])), f = simd_normalize(F3(Float(lookAt[0]), Float(lookAt[1]), Float(lookAt[2])) - eye); var r = simd_normalize(simd_cross(f, F3(0, 1, 0))), up = simd_cross(r, f); let c = Float(cos(lean)), s = Float(sin(lean)); (r, up) = (r * c + up * s, up * c - r * s)
    u.eye = F4(eye, 0); u.right = F4(r, 0); u.up = F4(up, 0); u.front = F4(f, 0); let px = Double(h) / 2868 * fine; u.view = F4(Float(w), Float(h), Float(Double(w) * lens), Float(px)); u.clock = F4(0, 9, 0, 80); u.g = F4(Float(turned), 1, 0, 0); u.g2 = F4(1, Float(power[1]), 1, Float(px))
    let n = 12 // The gas is looked at many times, a little different each time, so it has no grain.
    for i in 0..<n { run { b in pass(b, light, clear: i == 0 ? MTLClearColor() : nil) { e in var v = u; v.g.w = Float(i + 1); v.g2.x = Float(power[0] / Double(n)); e.setRenderPipelineState(gas); e.setFragmentBytes(&v, length: MemoryLayout<U>.stride, index: 2); e.setFragmentTexture(map, index: 0); e.setFragmentTexture(lump, index: 1); full(e) } } }
    run { b in
        pass(b, light) { e in e.setRenderPipelineState(sun); e.setVertexBuffer(at, offset: 0, index: 0); e.setVertexBytes(&u, length: MemoryLayout<U>.stride, index: 2); e.setVertexTexture(map, index: 0); e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: suns.count) }
        pass(b, out, clear: MTLClearColor(red: 8 / 255, green: 9 / 255, blue: 10 / 255, alpha: 1)) { e in
            var v = u; v.g2.z = Float(power[2]); e.setRenderPipelineState(show); e.setFragmentBytes(&v, length: MemoryLayout<U>.stride, index: 2); e.setFragmentTexture(light, index: 0); full(e)
            v = u; v.b = F4(0.9, 60, 0, 0); e.setRenderPipelineState(far); e.setVertexBytes(&v, length: MemoryLayout<U>.stride, index: 2); e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: 5000)
        }
    }
    shrink(out); return out
}

// MARK: one picture
func picture(_ url: URL) -> MTLTexture {
    let i = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(url as CFURL, nil)!, 0, nil)!, w = i.width, h = i.height, c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
    c.draw(i, in: CGRect(x: 0, y: 0, width: w, height: h)); let t = texture(.bgra8Unorm_srgb, w, h, mips: true, shared: true, [.shaderRead]); t.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: c.data!, bytesPerRow: w * 4); shrink(t); return t
}
CTFontManagerRegisterFontsForURL(app.appending(path: "App/Resources/InterVariable.ttf") as CFURL, .process, nil)
func inter(_ size: Double, _ weight: Double) -> CTFont { // as the app sets it
    let tag = { (s: String) in s.utf8.reduce(0) { $0 << 8 | Int($1) } }, shapes = ["cv01", "ss03"].map { [kCTFontOpenTypeFeatureTag as String: $0, kCTFontOpenTypeFeatureValue as String: 1] as [String: Any] }
    return CTFontCreateWithFontDescriptor(CTFontDescriptorCreateWithAttributes([kCTFontNameAttribute as String: "InterVariable", kCTFontVariationAttribute as String: [tag("wght"): weight, tag("opsz"): 32], kCTFontFeatureSettingsAttribute as String: shapes] as CFDictionary), size, nil)
}
let kBare = pipe("full_place", "bare_draw", .rgba32Float), kCopy = pipe("full_place", "copy_draw", .rgba32Float), kPhone = pipe("full_place", "phone_draw", .rgba32Float, over: true), kSeen = pipe("full_place", "seen_draw", .bgra8Unorm), kSum = pipe("full_place", "sum_draw", .rgba32Float, add: true)
func save(_ c: CGContext, _ to: String) { let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: to) as CFURL, "public.png" as CFString, 1, nil)!; CGImageDestinationAddImage(d, c.makeImage()!, nil); CGImageDestinationFinalize(d) }
func read(_ t: MTLTexture, _ go: (CGContext) -> Void) {
    let w = t.width, h = t.height, end = texture(.bgra8Unorm, w, h), out = gpu.makeBuffer(length: w * h * 4, options: .storageModeShared)!
    run { b in pass(b, end, clear: MTLClearColor()) { e in e.setRenderPipelineState(kSeen); e.setFragmentTexture(t, index: 0); full(e) }; let l = b.makeBlitCommandEncoder()!; l.copy(from: end, sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(), sourceSize: MTLSize(width: w, height: h, depth: 1), to: out, destinationOffset: 0, destinationBytesPerRow: w * 4, destinationBytesPerImage: w * h * 4); l.endEncoding() }
    go(CGContext(data: out.contents(), width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!)
}
/// The screen itself lies in the galaxy. Its black is the picture's black, and its edges are gone.
func bare(_ n: Int, _ back: MTLTexture, _ screen: MTLTexture, _ to: MTLTexture) {
    let p = panels[n]; var o = [F4(Float(n * to.width), Float(to.width), Float(to.height), Float(p.top)), F4(Float(p.from), Float(p.to), Float(Double(screen.height) / Double(screen.width)), Float(p.size))]
    run { b in pass(b, to, clear: MTLClearColor()) { e in e.setRenderPipelineState(kBare); e.setFragmentBytes(&o, length: 32, index: 0); e.setFragmentTexture(back, index: 0); e.setFragmentTexture(screen, index: 1); full(e) } }
}
func draw(_ n: Int, _ back: MTLTexture, _ w: Int, _ h: Int, _ to: String) {
    let p = panels[n], one = texture(.rgba32Float, w, h), sum = texture(.rgba32Float, w, h), screen = picture(here.appending(path: "screens/\(p.screen).png")), rad = Double.pi / 180
    let turn = simd_quatd(angle: p.roll * rad, axis: [0, 0, 1]) * simd_quatd(angle: p.yaw * rad, axis: [0, 1, 0]) * simd_quatd(angle: p.pitch * rad, axis: [1, 0, 0]); func a(_ v: SIMD3<Double>) -> F4 { F4(F3(turn.act(v)), 0) }
    let wide = 69.0, edge = 1.75, tall = wide * Double(screen.height) / Double(screen.width); var o = Pose(); o.x = a([1, 0, 0]); o.y = a([0, 1, 0]); o.z = a([0, 0, 1]); o.at = F4(Float(p.x), Float(p.y), 0, Float(p.far)); o.half = F4(Float(wide / 2 + edge), Float(tall / 2 + edge), 4.3, 12.4); o.pic = F4(Float(n) / Float(panels.count), 1 / Float(panels.count), 47.5, 1)
    if open { bare(n, back, screen, sum) }
    let shots = open ? 0 : 40
    for i in 0..<shots { run { b in // seen many times, each a part of a pixel aside, so every edge is smooth
        o.view = F4(Float(w), Float(h), Float(Double(h) / 2 / tan(14 * rad)), Float(i))
        pass(b, one, clear: MTLClearColor()) { e in var from = F4(Float(n * w), 0, 0, 0); e.setRenderPipelineState(kCopy); e.setFragmentTexture(back, index: 0); e.setFragmentBytes(&from, length: 16, index: 0); full(e); e.setRenderPipelineState(kPhone); e.setFragmentBytes(&o, length: MemoryLayout<Pose>.stride, index: 0); e.setFragmentTexture(screen, index: 0); e.setFragmentTexture(back, index: 1); full(e) }
        pass(b, sum, clear: i == 0 ? MTLClearColor() : nil) { e in var share = Float(1) / Float(shots); e.setRenderPipelineState(kSum); e.setFragmentTexture(one, index: 0); e.setFragmentBytes(&share, length: 4, index: 0); full(e) }
    } }
    read(sum) { c in
        let k = Double(h) / 2868, size = 172 * k, f = inter(size, 590); c.setAllowsFontSmoothing(false); c.setFillColor(red: 0.969, green: 0.973, blue: 0.973, alpha: 1)
        for (i, line) in p.words.enumerated() {
            let l = CTLineCreateWithAttributedString(NSAttributedString(string: line, attributes: [.init(kCTFontAttributeName as String): f, .init(kCTKernAttributeName as String): size * -0.035, .init(kCTForegroundColorFromContextAttributeName as String): true]))
            c.textPosition = CGPoint(x: (Double(w) - CTLineGetTypographicBounds(l, nil, nil, nil) + size * -0.035) / 2 + size * 0.0175, y: Double(h) - (330 + Double(i) * 180) * k); CTLineDraw(l, c)
        }
        save(c, to)
    }
}

let a = CommandLine.arguments, began = Date()
if a.count > 3, a[1] == "sky" { // only the sky, with a line where each picture ends
    let h = Int(a[3])!, w = h * 1320 / 2868 * panels.count, s = sky(w, h), t = texture(.rgba32Float, w, h); run { b in pass(b, t, clear: MTLClearColor()) { e in var from = F4(); e.setRenderPipelineState(kCopy); e.setFragmentTexture(s, index: 0); e.setFragmentBytes(&from, length: 16, index: 0); full(e) } }
    read(t) { c in c.setFillColor(gray: 1, alpha: 0.35); for i in 1..<panels.count { c.fill(CGRect(x: i * w / panels.count, y: 0, width: 1, height: h)) }; save(c, a[2]) }
} else if a.count > 4, a[1] == "all" {
    let w = Int(a[3])!, h = Int(a[4])!, s = sky(w * panels.count, h); for n in panels.indices { draw(n, s, w, h, "\(a[2])/\(panels[n].name).png") }
} else if a.count > 5, a[1] == "one" { let n = Int(a[2])! - 1, w = Int(a[4])!, h = Int(a[5])!; draw(n, sky(w * panels.count, h), w, h, a[3]) } else { print("store all <folder> <w> <h>") }
print(String(format: "%.1f s", Date().timeIntervalSince(began)))
