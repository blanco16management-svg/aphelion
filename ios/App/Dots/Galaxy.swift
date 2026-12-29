import Metal
import simd
import CoreGraphics
import QuartzCore

/// How you see the galaxy: what you look at, from where, and where on the screen that lies.
struct Seat: Equatable {
    /// The place in the galaxy that you look at. The middle is zero, and the arms reach out to about 100.
    var at = SIMD3<Double>(0, 0, 0)
    /// Around it, above it, and how far away. In radians, and in the galaxy's own measure.
    var around = 0.0, above = 0.127, far = 173.0, roll = 0.0
    /// How many points on the screen one step in the galaxy is.
    var zoom = 2.4
    /// Where on the screen it lies, in points from the top left corner.
    var spot = CGPoint(x: 201, y: 700)
    /// Light: the gas, the stars, and the sky behind them.
    var gas = 0.9, stars = 1.0, sky = 1.0
    /// How much of its color it shows.
    var color = 1.0
    /// A quiet place for words, and how quiet.
    var words = CGRect(x: 0, y: 0, width: 1, height: 1), calm = 0.0
    var blur = 0.0

    /// Everything that glides, as one list of numbers. Distances glide evenly in how much larger things get.
    var list: [Double] {
        get { [at.x, at.y, at.z, around, above, log(far), roll, log(zoom), spot.x, spot.y, gas, stars, sky, color, words.midX, words.midY, words.width, words.height, calm, blur] }
        set { let v = newValue; at = [v[0], v[1], v[2]]; around = v[3]; above = v[4]; far = exp(v[5]); roll = v[6]; zoom = exp(v[7]); spot = CGPoint(x: v[8], y: v[9]); gas = v[10]; stars = v[11]; sky = v[12]; color = v[13]; words = CGRect(x: v[14] - v[16] / 2, y: v[15] - v[17] / 2, width: v[16], height: v[17]); calm = v[18]; blur = v[19] }
    }
    var eye: SIMD3<Double> { at + SIMD3(cos(above) * sin(around), sin(above), cos(above) * cos(around)) * far }
    /// Right, up and forward, as the camera sees them. Also from straight above.
    var view: (SIMD3<Double>, SIMD3<Double>, SIMD3<Double>) {
        let front = -SIMD3(cos(above) * sin(around), sin(above), cos(above) * cos(around)), right = SIMD3(cos(around), 0, -sin(around)), up = simd_cross(right, front), c = cos(roll), n = sin(roll)
        return (right * c + up * n, up * c - right * n, front)
    }
}

/// The galaxy. It glides from one seat to the next, and never jumps, however often you change your mind on the way.
final class Galaxy {
    private(set) var seat = Seat()
    /// Where it is going.
    var goal = Seat() { didSet { if !begun { settle() }; if goal != oldValue { stir?() } } }
    /// How quickly it gets there. Higher is quicker.
    var speed = 3.2
    /// It turns by itself, slowly.
    var spin = -0.012
    /// How much faster than that, while something is measured. It speeds up and slows down softly.
    var hurry = 0.0
    private(set) var hurried = 0.0
    /// From megabits per second: ten times the speed looks about three times as fast.
    static func hurry(_ speed: Double) -> Double { min(3.2, 0.16 * pow(max(0, speed), 0.42)) }
    /// A way from place to place, and how far along it you are. While there is one, it decides where you are.
    var route: ((Double) -> Seat)?, along = 0.0
    /// Which parts of it are lit, while you build it in the first start. Nil when all of it is.
    var build: Build?
    /// How your hand holds the phone, and how far your finger has pulled.
    var lean = SIMD2<Double>.zero, pull = 0.0
    /// The colors you chose, for every galaxy, or for this one alone. They flow into each other.
    static var tone = Tone.blue
    var tone: Tone?
    private var tint = Galaxy.tone.matrix
    /// All of its light: 0 is dark.
    var light = 1.0
    /// Fine dust close by. It shifts more than the galaxy when you tilt the phone, and that shows how deep it all is.
    var motes = 0.24
    /// Nobody has touched it for a while. It comes to a stop so softly that you don't see it, and starts again as softly.
    var drowsy = false
    /// Something lies over it, so it may stop sooner.
    var covered = false
    private var pep = 1.0
    var asleep: Bool { drowsy && pep < 0.02 && resting && hurried < 0.02 && simd_almost_equal_elements(tint, (tone ?? Galaxy.tone).matrix, 0.004) }
    /// Nothing but the slow turning goes on, and your hand holds the phone still.
    var steady: Bool { resting && hurried < 0.05 && simd_length(lean - leaned) < 0.002 }
    /// It is needed at full speed again, right now.
    var stir: (() -> Void)?
    private var begun = false, turn = 0.4, time = 0.0
    private var first: [Double], firstWay: [Double], second: [Double], secondWay: [Double]
    private var wave = 99.0, wavePower = 0.0, shown = 0.0, leaned = SIMD2<Double>.zero
    private var form = -1.0, formed = 1.0, held = 0.0, size = 40.0, flick = 0.0, grip: (at: Double, when: Double)?, felt = 0.0
    private var was: SIMD3<Double>?, drift = SIMD3<Double>.zero
    /// How fast you are going, from 0 to about 1. The dust shows it.
    private(set) var rush = 0.0

    init() { first = Seat().list; second = first; firstWay = first.map { _ in 0 }; secondWay = firstWay }

    /// Straight there, without gliding.
    func settle() { begun = true; first = goal.list; second = first; firstWay = first.map { _ in 0 }; secondWay = firstWay; seat = goal; was = nil; shown = 1; tint = (tone ?? Galaxy.tone).matrix }
    /// A little lower and darker than where it was, so it rises again.
    func dip(_ y: Double, dark: Double) { for i in [0, 1] { var s = Seat(); s.list = i == 0 ? first : second; s.spot.y += y; s.above = max(0.02, s.above - y * 0.0012); s.gas *= 1 - dark; s.stars *= 1 - dark; if i == 0 { first = s.list } else { second = s.list } } }
    /// All of its stars lie in the logo, seen from straight above, so it looks flat. Then the ring tips over, spins, and pours out into the arms.
    /// Slow is for the first start.
    func pour(from logo: Seat, to: Seat, slow: Bool) {
        goal = logo; settle(); goal = to; form = 0; formed = slow ? 0.72 : 1; held = turn; dusty = 0; size = Double(Mark.size) / logo.zoom; speed = slow ? 1.9 : 2.7
    }
    var pouring: Bool { form >= 0 }
    /// The lines that show speed are for flying, not for the opening.
    private var dusty = 1.0
    /// A ring of light that runs outwards from the middle.
    func ring(_ power: Double = 1) { wave = 0; wavePower = power; stir?() }
    /// Nothing but the slow turning is going on.
    private var coloring = false
    var resting: Bool { !coloring && rush < 0.01 && abs(hurry - hurried) < 0.02 && wave > 2 && form < 0 && grip == nil && abs(flick) < 0.05 && build?.moving != true && zip(first, second).allSatisfy { abs($0 - $1) < 0.002 } && zip(first, goal.list).allSatisfy { abs($0 - $1) < 0.002 } }

    func step(_ dt: Double, calm: Bool) {
        pep += ((drowsy ? 0 : 1) - pep) * (1 - exp(-dt * (drowsy ? 0.45 : 2.5)))
        time += calm ? 0 : dt * pep; let ink = (tone ?? Galaxy.tone).matrix; coloring = !simd_almost_equal_elements(tint, ink, 0.004); tint = calm || !coloring ? ink : tint + (1 - exp(-dt * 4.2)) * (ink - tint)
        if let route { goal = route(along) }
        build?.step(calm ? 9 : dt)
        if calm { first = goal.list; second = first; form = -1; wave = 99 } else {
            // Two springs after each other: it starts softly, and lands softly.
            // The logo lies still until iOS's own picture of it is gone.
            let want = pouring && form < 0.13 ? first : goal.list, w = speed * 2, e = exp(-w * dt)
            // The quiet place for the words gets there long before the galaxy does, so you can read on the way.
            let w2 = w * 3, e2 = exp(-w2 * dt)
            func glide(_ x: inout [Double], _ v: inout [Double], _ to: [Double]) { for i in x.indices { let (w, e) = 14...18 ~= i ? (w2, e2) : (w, e), d = x[i] - to[i], t = (v[i] + w * d) * dt; x[i] = to[i] + (d + t) * e; v[i] = (v[i] - w * t) * e } }
            glide(&first, &firstWay, want); glide(&second, &secondWay, first)
            var quick = 0.0
            if form >= 0 { let t = form; form += dt * formed; quick = -46 * max(0, t - 0.12) * exp(-3.4 * max(0, t - 0.12)) * formed; if form > 1.6 { form = -1 } }
            if form < 0 { dusty = min(1, dusty + dt * 0.8) }
            wave += dt; hurried += (hurry - hurried) * (1 - exp(-dt * 1.8)); if grip == nil { turn += (spin * pep - hurried + quick + flick) * dt; flick *= exp(-dt * 1.3) }
        }
        shown = 1
        leaned += (lean - leaned) * (1 - exp(-dt * 5))
        var s = goal; s.list = second; s.around += leaned.x; s.above += leaned.y; seat = s
        let eye = s.eye; if let w = was { let v = (eye - w) / max(dt, 0.001); drift = v * 0.045; rush += (min(1, simd_length(v) / max(s.far * 0.9, 1)) - rush) * (1 - exp(-dt * 12)) }; was = eye
    }

    // MARK: Your finger

    /// Where in the galaxy a place on the screen is.
    private func under(_ p: CGPoint) -> SIMD2<Double>? {
        let s = seat, e = s.eye, (right, up, front) = s.view, k = 1 / (s.zoom * s.far), d = front + right * (Double(p.x - s.spot.x) * k) + up * (Double(s.spot.y - p.y) * k)
        guard d.y * e.y < -1e-6 else { return nil }; let q = e - d * (e.y / d.y); return SIMD2(q.x, q.z)
    }
    /// It lies under your finger like a record: it turns exactly as far as you turn it.
    func touch(_ p: CGPoint) {
        guard let q = under(p), !Motion.calm else { return }
        stir?()
        let a = atan2(q.y, q.x), now = CACurrentMediaTime(); guard let g = grip else { grip = (a, now); flick = 0; felt = 0; Feel.touch(0.5); return }
        // Close to the middle the smallest move is a whole turn, so there it counts for less.
        var d = a - g.at; d -= (d / (2 * .pi)).rounded() * 2 * .pi; d *= min(1, simd_length(q) / 22); d = min(0.5, max(-0.5, d))
        turn += d; flick += (min(7, max(-7, d / max(0.004, now - g.when))) - flick) * 0.35; grip = (a, now); felt += abs(d); if felt > 0.16 { felt = 0; Feel.step() }
    }
    func release() { if let g = grip, CACurrentMediaTime() - g.when > 0.09 { flick = 0 }; grip = nil }
    /// Where a place in the galaxy is on the screen, and how far away.
    func spot(_ p: SIMD3<Double>) -> (at: CGPoint, far: Double) {
        let s = seat, c = cos(turn), n = sin(turn), w = SIMD3(p.x * c - p.z * n, p.y, p.x * n + p.z * c) - s.eye, (right, up, front) = s.view, z = max(0.5, simd_dot(w, front)), k = s.zoom * s.far / z
        return (CGPoint(x: s.spot.x + simd_dot(w, right) * k, y: s.spot.y - simd_dot(w, up) * k), z)
    }

    // MARK: Drawing

    private struct Sky { var eye = F4(), right = F4(), up = F4(), front = F4(), view = F4(), at = F4(), g = F4(), light = F4(), zone = F4(), calm = F4(), lens = F4(), drift = F4(), logo = F4(), ring = F4(), red = F4(), green = F4(), blue = F4() }
    private typealias F4 = SIMD4<Float>

    /// What the graphics chip needs, made once and shared.
    final class Kit {
        let gas, show, suns, far, dust: MTLRenderPipelineState
        let map, lump: MTLTexture, stars: MTLBuffer, count: Int
        fileprivate(set) var ready = false
        init?(_ d: MTLDevice, _ q: MTLCommandQueue, _ lib: MTLLibrary, stars data: Data, fine: Bool, to format: MTLPixelFormat) {
            func pipe(_ v: String, _ f: String, _ format: MTLPixelFormat, _ how: MTLBlendFactor?) -> MTLRenderPipelineState? {
                let p = MTLRenderPipelineDescriptor(); p.vertexFunction = lib.makeFunction(name: v); p.fragmentFunction = lib.makeFunction(name: f); let c = p.colorAttachments[0]!; c.pixelFormat = format
                if let how { c.isBlendingEnabled = true; c.sourceRGBBlendFactor = .one; c.destinationRGBBlendFactor = how; c.sourceAlphaBlendFactor = .zero; c.destinationAlphaBlendFactor = .one }
                return try? d.makeRenderPipelineState(descriptor: p)
            }
            // Light on light, but never brighter than white.
            guard let gas = pipe("sky_full", "sky_gas", .rgba16Float, nil), let show = pipe("sky_full", "sky_show", format, .oneMinusSourceColor), let suns = pipe("sky_suns", "sky_sun", format, .oneMinusSourceColor), let far = pipe("sky_far", "sky_sun", format, .oneMinusSourceColor), let dust = pipe("sky_dust", "sky_speck", format, .oneMinusSourceColor),
                  !data.isEmpty, let b = data.withUnsafeBytes({ d.makeBuffer(bytes: $0.baseAddress!, length: $0.count, options: .storageModeShared) }) else { return nil }
            let side = fine ? 2048 : 1024, m = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: side, height: side, mipmapped: true); m.usage = [.shaderRead, .shaderWrite]; m.storageMode = .private
            let l = MTLTextureDescriptor(); l.textureType = .type3D; l.pixelFormat = .r16Float; l.width = 64; l.height = 64; l.depth = 64; l.usage = [.shaderRead, .shaderWrite]; l.storageMode = .private
            guard let map = d.makeTexture(descriptor: m), let lump = d.makeTexture(descriptor: l), let f1 = lib.makeFunction(name: "sky_map"), let f2 = lib.makeFunction(name: "sky_lump"), let p1 = try? d.makeComputePipelineState(function: f1), let p2 = try? d.makeComputePipelineState(function: f2), let c = q.makeCommandBuffer(), let e = c.makeComputeCommandEncoder() else { return nil }
            (self.gas, self.show, self.suns, self.far, self.dust, self.map, self.lump, self.stars, count) = (gas, show, suns, far, dust, map, lump, b, data.count / 12)
            e.setComputePipelineState(p1); e.setTexture(map, index: 0); e.dispatchThreadgroups(MTLSize(width: side / 32, height: side / 16, depth: 1), threadsPerThreadgroup: MTLSize(width: 32, height: 16, depth: 1))
            e.setComputePipelineState(p2); e.setTexture(lump, index: 0); e.dispatchThreadgroups(MTLSize(width: 16, height: 16, depth: 16), threadsPerThreadgroup: MTLSize(width: 4, height: 4, depth: 4)); e.endEncoding()
            if let x = c.makeBlitCommandEncoder() { x.generateMipmaps(for: map); x.endEncoding() }
            c.commit(); ready = true // the same queue draws with it later, so it is always done by then
        }
    }
    private var small: MTLTexture?, glows: [MTLTexture] = [], glow = 0, cells = [UInt8](repeating: 0, count: 48 * 48)
    /// Not all of it is lit: you are still building it, or it only just opened.
    private var lit: Bool { build != nil || form >= 0 }
    /// How much light there is where, as a small picture that the chip looks things up in.
    private func shine(_ d: MTLDevice) {
        if glows.isEmpty { let t = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .r8Unorm, width: 48, height: 48, mipmapped: false); t.usage = .shaderRead; t.storageMode = .shared; glows = (0..<3).compactMap { _ in d.makeTexture(descriptor: t) } }
        guard lit, glows.count == 3 else { return }
        // The color runs out from the middle, behind the stars.
        let edge = form < 0 ? 400 : max(0, form - 0.30) * 190, b = build
        for y in 0..<48 { for x in 0..<48 {
            let p = SIMD2((Double(x) + 0.5) / 48 * 264 - 132, (Double(y) + 0.5) / 48 * 264 - 132), r = simd_length(p), open = min(1, max(0, (edge - r) / 46))
            cells[y * 48 + x] = UInt8(min(1, max(0, (b?.light(p, r) ?? 0.75) * open * open * (3 - 2 * open))) * 255)
        } }
        glow = (glow + 1) % 3; glows[glow].replace(region: MTLRegionMake2D(0, 0, 48, 48), mipmapLevel: 0, withBytes: cells, bytesPerRow: 48)
    }

    private func sky(_ size: CGSize, _ scale: Double) -> Sky {
        let s = seat, eye = s.eye, (right, up, front) = s.view
        func f(_ v: SIMD3<Double>) -> F4 { F4(Float(v.x), Float(v.y), Float(v.z), 0) }
        let w = Double(size.width), h = Double(size.height), all = light * shown * shown
        var u = Sky(eye: f(eye), right: f(right), up: f(up), front: f(front))
        u.view = F4(Float(w), Float(h), Float(s.zoom * s.far * scale), Float(scale))
        u.at = F4(Float(s.spot.x * scale - w / 2), Float(h / 2 - s.spot.y * scale), 0.40, Float(time))
        u.g = F4(Float(turn), 1, 3, Float(wave * 96))
        // From further away more of it lies behind each pixel, and it would get brighter. The lens takes that back.
        u.light = F4(Float(s.gas * 1.9), Float(s.stars * 1.5), Float(all), Float(s.color))
        u.zone = F4(Float(s.words.midX * scale - w / 2), Float(h / 2 - s.words.midY * scale), Float(s.words.width / 2 * scale), Float(s.words.height / 2 * scale))
        u.calm = F4(Float(s.calm + (0.94 - s.calm) * min(1, rush * 1.6) * min(1, s.calm * 4)), Float(max(min(1, rush * 2.2), motes * min(1, s.stars) * (1 - s.blur)) * light * dusty * min(1, shown)), Float(min(90, max(14, s.far * 0.55))), Float(s.sky * light * min(1, shown)))
        u.lens = F4(Float(s.blur), Float(s.far), Float(wavePower * exp(-wave * 1.1)), 1)
        u.logo = F4(Float(form), Float(self.size), Float(held), lit ? 1 : 0); u.ring = F4(Mark.hole.x, Mark.hole.y, 0, 0) * Float(self.size)
        u.drift = f(drift); u.red = f(tint.columns.0); u.green = f(tint.columns.1); u.blue = f(tint.columns.2); return u
    }
    /// The soft part, into a small picture of its own. Call it before the pass that shows everything.
    func gas(_ k: Kit, _ cmd: MTLCommandBuffer, size: CGSize, scale: Double, part: Double = 4) {
        shine(cmd.device)
        guard light * shown > 0.002, seat.gas > 0.002 else { return }
        let w = max(1, Int(size.width / part)), h = max(1, Int(size.height / part))
        if small?.width != w || small?.height != h { let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: w, height: h, mipmapped: false); d.usage = [.renderTarget, .shaderRead]; d.storageMode = .private; small = cmd.device.makeTexture(descriptor: d) }
        let p = MTLRenderPassDescriptor(), c = p.colorAttachments[0]!; c.texture = small; c.loadAction = .dontCare; c.storeAction = .store
        guard let e = cmd.makeRenderCommandEncoder(descriptor: p) else { return }
        var u = sky(CGSize(width: w, height: h), scale / part); e.setRenderPipelineState(k.gas); e.setFragmentBytes(&u, length: MemoryLayout<Sky>.stride, index: 0); e.setFragmentTexture(k.map, index: 0); e.setFragmentTexture(k.lump, index: 1); if glows.count == 3 { e.setFragmentTexture(glows[glow], index: 2) }; e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3); e.endEncoding()
    }
    func draw(_ k: Kit, _ e: MTLRenderCommandEncoder, size: CGSize, scale: Double, part: Double = 1) {
        guard light > 0.002 else { return }
        var u = sky(size, scale); e.setVertexBytes(&u, length: MemoryLayout<Sky>.stride, index: 0); e.setFragmentBytes(&u, length: MemoryLayout<Sky>.stride, index: 0)
        if shown > 0.002 {
            if let small, seat.gas > 0.002 { e.setRenderPipelineState(k.show); e.setFragmentTexture(small, index: 0); e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3) }
            e.setRenderPipelineState(k.suns); e.setVertexBuffer(k.stars, offset: 0, index: 1); e.setVertexTexture(k.map, index: 0); if glows.count == 3 { e.setVertexTexture(glows[glow], index: 1) }; e.setVertexBytes(Mark.ring, length: 8 * 256, index: 2); e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: Int(Double(k.count) * part))
        }
        if seat.sky > 0.002 { e.setRenderPipelineState(k.far); e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: 6200) }
        if rush > 0.01 || motes > 0.01 { e.setRenderPipelineState(k.dust); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: 1400) }
    }
}

/// What is lit while you build your galaxy: the middle when you choose a search engine, a part of an arm for every favorite, and in the end all of it.
final class Build {
    var core = 0.0, all = 0.0
    /// Where stars have landed, and how brightly each one shines around itself.
    var spots: [SIMD2<Double>: Double] = [:]
    private var now = (core: 0.0, all: 0.0, spots: [SIMD2<Double>: Double]()), way = (core: 0.0, all: 0.0)
    private(set) var moving = true
    /// A flash that dies away.
    func flash(_ v: Double = 0.5) { now.core += v }
    func step(_ dt: Double) {
        let k = 1 - exp(-dt * 5.5), slow = 1 - exp(-dt * 2.6), was = now
        now.core += (core - now.core) * k; now.all += (all - now.all) * slow
        for (p, v) in spots { now.spots[p, default: 0] += (v - now.spots[p, default: 0]) * k }
        for p in now.spots.keys where spots[p] == nil { now.spots[p]! *= 1 - k; if now.spots[p]! < 0.004 { now.spots[p] = nil } }
        moving = abs(was.core - now.core) + abs(was.all - now.all) > 0.0004 || now.spots.contains { abs($0.value - (was.spots[$0.key] ?? 0)) > 0.0004 }
    }
    func light(_ p: SIMD2<Double>, _ r: Double) -> Double {
        var v = now.core / (1 + pow(r / 17, 4)) * 0.95
        for (q, k) in now.spots { let d = p - q, f = 1 - simd_length_squared(d) / 1500; if f > 0 { v += k * f * f * 0.75 } }
        return min(1, max(v, now.all * 0.75))
    }
}
