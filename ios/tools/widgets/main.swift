// Makes what the widgets show: the galaxy as still pictures, and Aphelion's own icons as symbols for Control Center and the app icon's menu.
// Run it with: tools/widgets/make.sh
import SwiftUI
import Metal
import ImageIO

let ios = URL(filePath: CommandLine.arguments[1]), app = ios.appending(path: "App"), out = ios.appending(path: "Widgets/Assets.xcassets"), mine = app.appending(path: "Resources/Assets.xcassets")
func write(_ s: String, _ u: URL) { try! FileManager.default.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true); try! s.write(to: u, atomically: true, encoding: .utf8) }
let by = "\"info\" : { \"author\" : \"xcode\", \"version\" : 1 }"
write("{ \(by) }\n", out.appending(path: "Contents.json"))

// MARK: The galaxy

let gpu = MTLCreateSystemDefaultDevice()!, queue = gpu.makeCommandQueue()!
let lib = try! gpu.makeLibrary(source: ["Dots/Light.h", "Dots/Galaxy.metal"].map { try! String(contentsOf: app.appending(path: $0), encoding: .utf8).replacing("#include \"Light.h\"", with: "").replacing("#pragma once", with: "") }.joined(separator: "\n"), options: nil)
let kit = Galaxy.Kit(gpu, queue, lib, stars: try! Data(contentsOf: app.appending(path: "Resources/stars.bin")), fine: true, to: .bgra8Unorm)!
/// Bare is for the Lock Screen: white light with nothing behind it, because iOS gives it its color there.
func sky(_ name: String, _ w: Double, _ h: Double, bare: Bool = false, _ change: (inout Seat) -> Void) {
    // Drawn at twice the size and made smaller, so the stars are fine.
    let scale = 6.0, W = Int(w * scale), H = Int(h * scale), size = CGSize(width: W, height: H), g = Galaxy()
    let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: W, height: H, mipmapped: false); d.usage = [.renderTarget, .shaderRead]; d.storageMode = .shared; let tex = gpu.makeTexture(descriptor: d)!
    var s = Seat(); s.around = 0.10; s.above = 0.17; s.far = 175; s.spot = CGPoint(x: w / 2, y: h * 0.87); s.zoom = w * 0.0058; change(&s); g.goal = s; g.settle(); g.step(1 / 60, calm: false)
    let c = queue.makeCommandBuffer()!; g.gas(kit, c, size: size, scale: scale, part: 6)
    let p = MTLRenderPassDescriptor(), a = p.colorAttachments[0]!; a.texture = tex; a.loadAction = .clear; a.storeAction = .store; a.clearColor = bare ? MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1) : MTLClearColor(red: 8 / 255, green: 9 / 255, blue: 10 / 255, alpha: 1)
    let e = c.makeRenderCommandEncoder(descriptor: p)!; g.draw(kit, e, size: size, scale: scale); e.endEncoding(); c.commit(); c.waitUntilCompleted()
    var b = [UInt8](repeating: 0, count: W * H * 4); tex.getBytes(&b, bytesPerRow: W * 4, from: MTLRegionMake2D(0, 0, W, H), mipmapLevel: 0)
    if bare {
        for y in 0..<H { for x in 0..<W {
            // Thinner towards the edges, so nothing ends in a straight line.
            let i = (y * W + x) * 4, u = abs(Double(x) / Double(W) * 2 - 1), v = abs(Double(y) / Double(H) * 2 - 1), fade = { (t: Double) in let k = min(1, max(0, (1 - t) / 0.16)); return k * k * (3 - 2 * k) }
            let l = UInt8(pow(Double(max(b[i], b[i + 1], b[i + 2])) / 255, 1.15) * fade(u) * fade(v) * 255); b[i] = l; b[i + 1] = l; b[i + 2] = l; b[i + 3] = l
        } }
    }
    let how = (bare ? CGImageAlphaInfo.premultipliedFirst : .noneSkipFirst).rawValue | CGBitmapInfo.byteOrder32Little.rawValue, rgb = CGColorSpace(name: CGColorSpace.sRGB)!
    let big = CGContext(data: &b, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: rgb, bitmapInfo: how)!.makeImage()!
    let half = CGContext(data: nil, width: W / 2, height: H / 2, bitsPerComponent: 8, bytesPerRow: 0, space: rgb, bitmapInfo: how)!; half.interpolationQuality = .high; half.draw(big, in: CGRect(x: 0, y: 0, width: W / 2, height: H / 2))
    let dir = out.appending(path: "\(name).imageset"); write("{ \"images\" : [ { \"filename\" : \"sky.png\", \"idiom\" : \"universal\", \"scale\" : \"3x\" } ], \(by) }\n", dir.appending(path: "Contents.json"))
    let i = CGImageDestinationCreateWithURL(dir.appending(path: "sky.png") as CFURL, "public.png" as CFString, 1, nil)!; CGImageDestinationAddImage(i, half.makeImage()!, nil); CGImageDestinationFinalize(i)
}
/// The same place as on the home screen, with room for a word below it.
func home(_ s: inout Seat) { s.above = 0.52; s.around = 0.5; s.roll = -0.16; s.far = 170; s.zoom = 180 * 0.0052; s.spot = CGPoint(x: 90, y: 74); s.words = CGRect(x: 0, y: 136, width: 180, height: 60); s.calm = 0.85; s.stars = 0.20; s.gas = 0.9 }
sky("SkySmall", 180, 180) { home(&$0) }
sky("SkyPrivate", 180, 180) { home(&$0); $0.color = 0; $0.gas = 0.10; $0.stars = 0.09 }
sky("SkyWide", 376, 180) { $0.above = 0.13; $0.spot.y = 180 * 0.90; $0.zoom = 376 * 0.0050; $0.stars = 0.30 }
// Two tiles wide on the Lock Screen. All of it is inside, so no edge cuts it off.
sky("SkyLock", 180, 80, bare: true) { $0.above = 0.40; $0.around = 0.5; $0.roll = 0.06; $0.far = 420; $0.spot = CGPoint(x: 90, y: 38); $0.zoom = 180 * 0.0042; $0.gas = 0.30; $0.stars = 0.055; $0.sky = 0 }

// MARK: The icons

/// Lines become shapes, because iOS symbols can only be filled.
func shape(_ icon: String) -> CGPath {
    let all = CGMutablePath()
    for p in Icon.parts(icon) { all.addPath(p.fill ? p.path.cgPath : p.path.cgPath.copy(strokingWithWidth: 1.8, lineCap: .round, lineJoin: .round, miterLimit: 10)) }
    return all.normalized()
}
func words(_ p: CGPath, _ k: CGFloat, _ x: CGFloat, _ y: CGFloat) -> String {
    var s = ""; let n = { (q: CGPoint) in String(format: "%.3f %.3f", x + q.x * k, y + q.y * k) }
    p.applyWithBlock { e in let t = e.pointee, q = t.points
        switch t.type { case .moveToPoint: s += "M\(n(q[0]))"; case .addLineToPoint: s += "L\(n(q[0]))"; case .addQuadCurveToPoint: s += "Q\(n(q[0])) \(n(q[1]))"; case .addCurveToPoint: s += "C\(n(q[0])) \(n(q[1])) \(n(q[2]))"; case .closeSubpath: s += "Z"; @unknown default: break } }
    return s
}
for (name, icon) in [("search", "search"), ("tab", "plus"), ("private", "lock"), ("speed", "speed")] {
    // Apple's own drawing sheet for symbols: capital letters are 70.459 high, and the icon is a bit taller than they are.
    let p = shape(icon), k = 96.0 / 20, x = 1390.0, y = 1090.77 - 48
    let line = { (id: String, x1: Double, y1: Double, x2: Double, y2: Double) in "<line id=\"\(id)\" style=\"fill:none;stroke:#27AAE1;opacity:1;stroke-width:0.5;\" x1=\"\(x1)\" x2=\"\(x2)\" y1=\"\(y1)\" y2=\"\(y2)\"/>" }
    let svg = """
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
    <svg version="1.1" xmlns="http://www.w3.org/2000/svg" width="3300" height="2200">
    <g id="Notes"><rect height="2200" id="artboard" style="fill:white;opacity:1" width="3300" x="0" y="0"/><text id="template-version" style="stroke:none;fill:black;font-family:sans-serif;font-size:13;text-anchor:end;" transform="matrix(1 0 0 1 3036 1933)">Template v.3.0</text></g>
    <g id="Guides">\(line("Baseline-S", 263, 696, 3036, 696))\(line("Capline-S", 263, 625.541, 3036, 625.541))\(line("Baseline-M", 263, 1126, 3036, 1126))\(line("Capline-M", 263, 1055.54, 3036, 1055.54))\(line("Baseline-L", 263, 1556, 3036, 1556))\(line("Capline-L", 263, 1485.54, 3036, 1485.54))\(line("left-margin-Regular-M", x, 1030, x, 1150))\(line("right-margin-Regular-M", x + 96, 1030, x + 96, 1150))</g>
    <g id="Symbols"><g id="Regular-M"><path d="\(words(p, k, x, y))"/></g></g>
    </svg>

    """
    let dir = out.appending(path: "aphelion.\(name).symbolset"); write(svg, dir.appending(path: "symbol.svg")); write("{ \(by), \"symbols\" : [ { \"filename\" : \"symbol.svg\", \"idiom\" : \"universal\" } ] }\n", dir.appending(path: "Contents.json"))
    // The menu on the app icon takes a plain picture.
    let small = mine.appending(path: "Door-\(name).imageset"), box = 35.0, z = 26.0 / 20
    write("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"\(box)\" height=\"\(box)\" viewBox=\"0 0 \(box) \(box)\"><path d=\"\(words(p, z, 4.5, 4.5))\"/></svg>\n", small.appending(path: "icon.svg"))
    write("{ \"images\" : [ { \"filename\" : \"icon.svg\", \"idiom\" : \"universal\" } ], \(by), \"properties\" : { \"preserves-vector-representation\" : true, \"template-rendering-intent\" : \"template\" } }\n", small.appending(path: "Contents.json"))
}
