import SwiftUI
import MetalKit
import Synchronization

/// The sky behind a page that you pull down, and the light around the island. Costs nothing while there is nothing to see.
///
/// The edge of the sky is a plain view that moves in the same moment as the page, so the two never come apart. What is in the sky is drawn on a
/// thread of its own. Your finger never waits for it.
struct Pane: UIViewRepresentable {
    let ring: Ring, scene: Glass.Scene
    func makeUIView(context: Context) -> Glass { Glass(ring) }
    func updateUIView(_ v: Glass, context: Context) { v.show(scene) }
    static func dismantleUIView(_ v: Glass, coordinator: ()) { v.close() }

    final class Glass: UIView {
        struct Scene { var tab: Tab, on: Bool, room: Ring.Room, need: Ring.Need?, test: (() -> Ring.Rush)?, moving: Bool, color: Bool }
        /// The deepest you can pull with a finger, and the most room the open island needs.
        private static let deep: CGFloat = 372, broad: CGFloat = 250
        private let ring: Ring, sky = UIView(), left = UIImageView(image: Glass.bend), right = UIImageView(image: Glass.bend), stars = Sheet(solid: true), rim = Sheet(solid: false)
        private var scene: Scene?, link: CADisplayLink?, painter: Painter?, showing = false, gliding = false, began = 0.0, edge = 0.0

        init(_ r: Ring) {
            ring = r; super.init(frame: .zero)
            isUserInteractionEnabled = false; sky.backgroundColor = .black; sky.clipsToBounds = true; sky.isHidden = true; left.isHidden = true; right.isHidden = true; rim.isHidden = true
            right.transform = CGAffineTransform(scaleX: -1, y: 1); sky.addSubview(stars); for v in [sky, left, right, rim] { addSubview(v) }
            ring.wake = { [weak self] in self?.wake() }
        }
        required init?(coder: NSCoder) { nil }
        /// What lies outside a page's round corner.
        private static let bend: UIImage = UIGraphicsImageRenderer(size: CGSize(width: 36, height: 36)).image { c in
            let p = UIBezierPath(rect: CGRect(x: 0, y: 0, width: 36, height: 36)); p.append(UIBezierPath(ovalIn: CGRect(x: 0, y: 0, width: 72, height: 72))); p.usesEvenOddFillRule = true
            c.cgContext.clip(to: CGRect(x: 0, y: 0, width: 36, height: 36)); UIColor.black.setFill(); p.fill()
        }

        /// Not while the app is still opening: then every moment counts.
        override func didMoveToWindow() {
            super.didMoveToWindow(); guard window != nil, painter == nil else { return }
            Task { [weak self] in try? await Task.sleep(for: .seconds(1.2)); self?.warm() }
        }
        override func layoutSubviews() {
            super.layoutSubviews(); guard bounds.width > 1 else { return }
            stars.frame = CGRect(x: 0, y: 0, width: bounds.width, height: Self.deep); rim.frame = CGRect(x: 0, y: 0, width: bounds.width, height: Self.broad)
        }

        // MARK: The edge

        /// Called by the page itself, for every step it moves.
        private func follow(_ y: Double) {
            guard let s = scene, !gliding else { return }
            guard y > 0 else { if edge != 0 { edge = 0; veil(true) }; return }
            if edge == 0 { began = y > 24 ? CACurrentMediaTime() : 0; veil(false); wake() }
            // The page was already far down when it began, because it was still on its way back. Then the sky comes in fast, but doesn't jump.
            let k = began == 0 ? 1 : Ring.soft((CACurrentMediaTime() - began) / 0.16); if k >= 1 { began = 0 }
            edge = Ring.edge(y, top: s.room.top) * k; lay(edge, Ring.corner(y) * k)
            #if DEBUG
            Rehearsal.sky(y)
            #endif
        }
        /// The page glides back up, and the sky closes with it. The screen does both by itself.
        private func glide() {
            guard edge > 0 else { return }; gliding = true; lay(0, 0)
        }
        private func landed() { gliding = false; edge = 0; veil(true); wake() }
        private func veil(_ on: Bool) { sky.isHidden = on; left.isHidden = on; right.isHidden = on }
        private func lay(_ e: Double, _ r: Double) {
            let w = bounds.width; sky.frame = CGRect(x: 0, y: 0, width: w, height: e)
            // Half a point over each other, so no light comes through between them.
            left.frame = CGRect(x: 0, y: e - 0.5, width: r, height: r); right.frame = CGRect(x: w - r, y: e - 0.5, width: r, height: r)
        }

        // MARK: Every picture

        func show(_ s: Scene) {
            if scene?.tab !== s.tab {
                if let t = scene?.tab { t.slid = nil; t.glide = nil; t.landed = nil }
                if edge != 0 || gliding { sky.layer.removeAllAnimations(); left.layer.removeAllAnimations(); right.layer.removeAllAnimations(); landed() }
                s.tab.slid = { [weak self] in self?.follow($0) }; s.tab.glide = { [weak self] in self?.glide() }; s.tab.landed = { [weak self] in self?.landed() }
            }
            scene = s; if s.moving || ring.busy { wake() }
        }
        func close() { link?.invalidate(); link = nil; if let t = scene?.tab { t.slid = nil; t.glide = nil; t.landed = nil } }
        private func wake() {
            if link == nil { let l = CADisplayLink(target: Aim(self), selector: #selector(Aim.tick)); l.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120); l.add(to: .main, forMode: .common); link = l }
            if link?.isPaused == true { link?.isPaused = false }
        }
        /// The clock holds on to whoever it calls, so a weak stand-in takes the call.
        private final class Aim: NSObject { weak var v: Glass?; init(_ v: Glass) { self.v = v }; @objc func tick(_ l: CADisplayLink) { if let v { v.tick(l) } else { l.invalidate() } } }
        private func tick(_ l: CADisplayLink) {
            guard let s = scene, bounds.width > 1 else { l.isPaused = true; return }
            #if DEBUG
            let t0 = CACurrentMediaTime(); defer { Rehearsal.picture(CACurrentMediaTime() - t0) }
            #endif
            if began > 0 { follow(s.tab.pulled) }
            let p = ring.step(l.targetTimestamp, s.tab, s.on, s.room, s.need, s.test?())
            guard p.on else {
                // The last picture is an empty one, so the next time begins with nothing.
                if showing { showing = false; painter?.paint(Painter.Shot()) { [weak self] in Task { @MainActor in if self?.showing == false { self?.rim.isHidden = true } } } }
                if !s.moving, !ring.busy { l.isPaused = true }
                return
            }
            if painter == nil { painter = Painter(stars, rim) }
            if !showing { showing = true; if p.island { rim.isHidden = false } }
            painter?.paint(shot(p, s.color))
        }
        private func shot(_ p: Ring.Picture, _ color: Bool) -> Painter.Shot {
            let tone = Galaxy.tone, m = tone.matrix, ink = tone.inks
            func row(_ v: SIMD3<Double>) -> SIMD4<Float> { SIMD4(Float(v.x), Float(v.y), Float(v.z), 0) }
            func light(_ v: SIMD3<Float>, _ w: Float) -> SIMD4<Float> { SIMD4(v.x * v.x, v.y * v.y, v.z * v.z, w) }
            var u = Painter.Uniform(); u.size = [Float(bounds.width), 0, Float(traitCollection.displayScale), Float(CACurrentMediaTime().truncatingRemainder(dividingBy: 600))]
            u.body = p.body; u.space = [p.edge, 0, 0.34, 2.15]; u.now = p.now; u.was = p.was; u.line = p.line; u.look = [p.corner, color ? 1 : 0, p.black, p.island ? 1 : 0]
            u.red = row(m.columns.0); u.green = row(m.columns.1); u.blue = row(m.columns.2); u.warm = light(ink[0], p.even); u.rose = light(ink[2], p.clock); u.cold = light(ink[1], 0); u.rush = p.rush; u.pill = p.pill
            return Painter.Shot(u: u, sky: p.edge > 0.2, rim: p.island)
        }
        /// Everything is made and used once before you pull for the first time.
        func warm() { guard painter == nil, bounds.width > 1 else { return }; layoutIfNeeded(); painter = Painter(stars, rim); painter?.paint(Painter.Shot(warm: true)) }
    }

    /// A view that is drawn by the graphics chip.
    final class Sheet: UIView {
        override class var layerClass: AnyClass { CAMetalLayer.self }
        var metal: CAMetalLayer { layer as! CAMetalLayer }
        init(solid: Bool) {
            super.init(frame: .zero); isUserInteractionEnabled = false; isOpaque = solid; let m = metal; m.isOpaque = solid; m.device = SpaceView.Chip.device; m.pixelFormat = .bgra8Unorm; m.framebufferOnly = true; m.maximumDrawableCount = 3
            m.colorspace = CGColorSpace(name: CGColorSpace.sRGB); if solid { backgroundColor = .black }
        }
        required init?(coder: NSCoder) { nil }
        override func layoutSubviews() {
            super.layoutSubviews(); let k = traitCollection.displayScale, s = CGSize(width: (bounds.width * k).rounded(), height: (bounds.height * k).rounded())
            if s.width > 1, metal.drawableSize != s { metal.contentsScale = k; metal.drawableSize = s }
        }
    }
}

/// Draws the pictures on a thread of its own. When one takes too long, the next one is skipped and only the newest is drawn.
nonisolated final class Painter: @unchecked Sendable {
    struct Uniform: Sendable { var size = SIMD4<Float>(), body = SIMD4<Float>(), space = SIMD4<Float>(), now = SIMD4<Float>(), was = SIMD4<Float>(), line = SIMD4<Float>(), look = SIMD4<Float>(), red = SIMD4<Float>(), green = SIMD4<Float>(), blue = SIMD4<Float>(), warm = SIMD4<Float>(), rose = SIMD4<Float>(), cold = SIMD4<Float>(), rush = SIMD4<Float>(), pill = SIMD4<Float>() }
    /// One picture. Without anything it is an empty one.
    struct Shot: Sendable { var u = Uniform(), sky = false, rim = false, warm = false }
    private struct Desk { var next: Shot?, after: (@Sendable () -> Void)?, busy = false }

    private let device: MTLDevice, library: MTLLibrary, queue: MTLCommandQueue, map: MTLTexture, suns: MTLBuffer, many: Int, stars: CAMetalLayer, rim: CAMetalLayer
    private let desk = Mutex(Desk()), thread = DispatchQueue(label: "se.aphelion.painter", qos: .userInteractive)
    /// What was on them last, so each gets one empty picture at the end. Only used on the thread.
    private var lit = (sky: false, rim: false)

    @MainActor init?(_ s: Pane.Sheet, _ r: Pane.Sheet) {
        typealias Chip = SpaceView.Chip
        guard let device = Chip.device, let q = Chip.queue, let library = Chip.library, let kit = Chip.kit else { return nil }
        self.device = device; self.library = library; queue = q; map = kit.map; suns = kit.stars; many = min(8000, kit.count); stars = s.metal; rim = r.metal
    }

    /// Made on the thread as well, the first time it draws. That takes a moment.
    private var pipes: [MTLRenderPipelineState] = []
    private func make() -> [MTLRenderPipelineState] {
        // The sky, its stars, the island, and the stars in it. Stars are light on light, never brighter than white.
        [("halo_sky", "halo_gas", MTLBlendFactor.zero), ("halo_star", "halo_shine", .oneMinusSourceColor), ("halo_ring", "halo_line", .oneMinusSourceAlpha), ("halo_rush", "halo_spark", .oneMinusSourceColor)].compactMap { v, f, how -> MTLRenderPipelineState? in
            let p = MTLRenderPipelineDescriptor(), c = p.colorAttachments[0]!; p.vertexFunction = library.makeFunction(name: v); p.fragmentFunction = library.makeFunction(name: f); c.pixelFormat = .bgra8Unorm
            c.isBlendingEnabled = true; c.sourceRGBBlendFactor = .one; c.destinationRGBBlendFactor = how; c.sourceAlphaBlendFactor = .one; c.destinationAlphaBlendFactor = how == .zero ? .zero : .oneMinusSourceAlpha
            return try? device.makeRenderPipelineState(descriptor: p)
        }
    }

    func paint(_ s: Shot, then: (@Sendable () -> Void)? = nil) {
        let start = desk.withLock { d in d.next = s; d.after = then; let b = d.busy; d.busy = true; return !b }
        if start { thread.async { [self] in work() } }
    }
    private func work() {
        while true {
            let (s, after) = desk.withLock { d -> (Shot?, (@Sendable () -> Void)?) in let n = d.next, a = d.after; d.next = nil; d.after = nil; if n == nil { d.busy = false }; return (n, a) }
            guard let s else { return }
            autoreleasepool { draw(s) }; after?()
        }
    }
    private func draw(_ s: Shot) {
        let sky = s.sky || s.warm || lit.sky, edge = s.rim || s.warm || lit.rim; lit = (s.sky, s.rim)
        if pipes.isEmpty { pipes = make() }
        guard sky || edge, pipes.count == 4, let cmd = queue.makeCommandBuffer() else { return }
        func sheet(_ l: CAMetalLayer, _ solid: Bool, _ f: (MTLRenderCommandEncoder) -> Void) {
            guard l.drawableSize.width > 1, let d = l.nextDrawable() else { return }
            let p = MTLRenderPassDescriptor(), a = p.colorAttachments[0]!; a.texture = d.texture; a.loadAction = .clear; a.storeAction = .store; a.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: solid ? 1 : 0)
            guard let e = cmd.makeRenderCommandEncoder(descriptor: p) else { return }
            var u = s.u; u.size.y = Float(l.drawableSize.height) / max(1, u.size.z); if s.warm { u.size = [400, 400, 3, 0]; u.body = [200, 32, 63, 18]; u.space = [100, 0, 0.34, 2.15]; u.look = [18, 1, 0, 1]; u.pill = u.body }
            e.setVertexBytes(&u, length: MemoryLayout<Uniform>.stride, index: 0); e.setFragmentBytes(&u, length: MemoryLayout<Uniform>.stride, index: 0); f(e); e.endEncoding(); cmd.present(d)
        }
        if sky { sheet(stars, true) { e in
            guard s.sky || s.warm else { return }
            e.setRenderPipelineState(pipes[0]); e.setFragmentTexture(map, index: 0); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            if s.u.now.w > 0.01 || s.warm { e.setRenderPipelineState(pipes[1]); e.setVertexBuffer(suns, offset: 0, index: 1); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: many) }
            // A phone without an island has its small ring in the sky.
            if !s.rim { e.setRenderPipelineState(pipes[2]); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4) }
        } }
        if edge { sheet(rim, false) { e in
            guard s.rim || s.warm else { return }
            e.setRenderPipelineState(pipes[2]); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            if s.u.rush.z > 0.01 || s.warm { e.setRenderPipelineState(pipes[3]); e.setVertexBuffer(suns, offset: 0, index: 1); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: min(many, 900)) }
        } }
        cmd.commit()
    }
}
