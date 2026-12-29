import SwiftUI
import MetalKit
import CoreMotion

/// How the phone is held, so the galaxy leans a little with your hand.
final class Tilt {
    static let shared = Tilt()
    private let motion = CMMotionManager()
    private var rest: (Double, Double)?
    private(set) var now = CGPoint.zero
    func start() {
        guard motion.isDeviceMotionAvailable, !motion.isDeviceMotionActive, !Motion.calm else { return }
        motion.deviceMotionUpdateInterval = 1 / 30
        motion.startDeviceMotionUpdates(to: .main) { [weak self] m, _ in
            guard let self, let g = m?.gravity else { return }
            // What counts as straight follows your hand slowly, so it works lying down too.
            var r = self.rest ?? (g.x, g.y); r.0 += (g.x - r.0) * 0.01; r.1 += (g.y - r.1) * 0.01; self.rest = r
            self.now = CGPoint(x: max(-0.3, min(0.3, (g.x - r.0) * 0.5)), y: max(-0.3, min(0.3, (g.y - r.1) * 0.5)))
        }
    }
    func stop() { motion.stopDeviceMotionUpdates(); now = .zero; rest = nil }
}

/// Draws the galaxy. Costs nothing while it is not on screen.
struct SpaceView: UIViewRepresentable {
    let galaxy: Galaxy, sparks: Sparks, running: Bool, first: () -> Void
    func makeUIView(context: Context) -> Screen { Screen(galaxy, sparks, first) }
    func updateUIView(_ v: Screen, context: Context) { v.running = running }

    /// The graphics chip, and everything on it that can be shared.
    enum Chip {
        static let device = MTLCreateSystemDefaultDevice(), queue = device?.makeCommandQueue(), library = device?.makeDefaultLibrary()
        static let kit: Galaxy.Kit? = {
            guard let device, let queue, let library, let u = Bundle.main.url(forResource: "stars", withExtension: "bin"), let d = try? Data(contentsOf: u, options: .mappedIfSafe) else { return nil }
            // The first start flies close to it, so there it is drawn from a finer map.
            return Galaxy.Kit(device, queue, library, stars: d, fine: !AppDelegate.browser.prefs.introduced, to: .bgra8Unorm)
        }()
        /// For single stars in front of it. Light on light, never brighter than white.
        static func sparks() -> MTLRenderPipelineState? {
            guard let device, let library else { return nil }
            let p = MTLRenderPipelineDescriptor(), c = p.colorAttachments[0]!; p.vertexFunction = library.makeFunction(name: "spark_place"); p.fragmentFunction = library.makeFunction(name: "spark_draw")
            c.pixelFormat = .bgra8Unorm; c.isBlendingEnabled = true; c.sourceRGBBlendFactor = .one; c.destinationRGBBlendFactor = .oneMinusSourceColor; c.sourceAlphaBlendFactor = .zero; c.destinationAlphaBlendFactor = .one
            return try? device.makeRenderPipelineState(descriptor: p)
        }
        static let clear = MTLClearColor(red: 8 / 255, green: 9 / 255, blue: 10 / 255, alpha: 1)

        /// The galaxy as it looks from one place, standing still. The chip draws it, and nothing waits for that.
        static func picture(_ seat: Seat, _ size: CGSize, scale: CGFloat, tone: Tone? = nil) async -> UIImage? {
            let w = Int(size.width * scale), h = Int(size.height * scale), m = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: max(1, w), height: max(1, h), mipmapped: false); m.usage = [.renderTarget, .shaderRead]; m.storageMode = .shared
            guard w > 0, h > 0, let kit, let t = device?.makeTexture(descriptor: m), let c = queue?.makeCommandBuffer() else { return nil }
            let g = Galaxy(), full = CGSize(width: w, height: h); g.tone = tone; g.goal = seat; g.settle(); g.step(0, calm: true); g.gas(kit, c, size: full, scale: Double(scale), part: 2)
            let p = MTLRenderPassDescriptor(), a = p.colorAttachments[0]!; a.texture = t; a.loadAction = .clear; a.storeAction = .store; a.clearColor = clear
            guard let e = c.makeRenderCommandEncoder(descriptor: p) else { return nil }
            g.draw(kit, e, size: full, scale: Double(scale)); e.endEncoding()
            await withCheckedContinuation { (k: CheckedContinuation<Void, Never>) in c.addCompletedHandler { @Sendable _ in k.resume() }; c.commit() }
            return await image(Drawn(t: t), w, h, scale)
        }
        private nonisolated struct Drawn: @unchecked Sendable { let t: MTLTexture }
        @concurrent private static func image(_ d: Drawn, _ w: Int, _ h: Int, _ scale: CGFloat) async -> UIImage? {
            let t = d.t
            var b = [UInt8](repeating: 0, count: w * h * 4); t.getBytes(&b, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
            guard let d = CGDataProvider(data: Data(b) as CFData), let i = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue), provider: d, decode: nil, shouldInterpolate: true, intent: .defaultIntent) else { return nil }
            return UIImage(cgImage: i, scale: scale, orientation: .up)
        }
    }

    final class Screen: MTKView, MTKViewDelegate {
        private let galaxy: Galaxy, sparks: Sparks, room = DispatchSemaphore(value: 3)
        var running = false { didSet { guard running != oldValue else { return }; isPaused = !running; last = 0; running ? Tilt.shared.start() : Tilt.shared.stop(); if running { stir() } } }
        /// Full speed at once, also when it had gone to sleep.
        private func stir() { rest = CACurrentMediaTime(); guard running else { return }; if galaxy.drowsy { galaxy.drowsy = false; Tilt.shared.start() }; if preferredFramesPerSecond < 60 { preferredFramesPerSecond = 120 } }
        private var pictures = 0, drawn = CGSize.zero
        private var pipe: MTLRenderPipelineState?, buffers: [MTLBuffer] = [], turn = 0, last = 0.0, rest = 0.0, first: (() -> Void)?
        init(_ g: Galaxy, _ s: Sparks, _ f: @escaping () -> Void) {
            galaxy = g; sparks = s; first = f
            super.init(frame: .zero, device: Chip.device)
            isUserInteractionEnabled = false; isOpaque = true; colorPixelFormat = .bgra8Unorm; framebufferOnly = true; preferredFramesPerSecond = 120
            clearColor = Chip.clear; backgroundColor = UIColor(Look.bg)
            (layer as? CAMetalLayer)?.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
            isPaused = true; delegate = self; g.stir = { [weak self] in self?.stir() }
        }
        required init(coder: NSCoder) { fatalError() }
        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
        func draw(in view: MTKView) {
            guard drawableSize.width > 1 else { return }
            let now = CACurrentMediaTime(), was = last == 0 ? now - 0.016 : last, dt = min(0.05, now - was), scale = contentScaleFactor, hand = Tilt.shared.now
            // Asleep: the last picture stays, and nothing is drawn.
            if galaxy.asleep, !sparks.busy, first == nil, drawn == drawableSize { last = now; return }
            guard let cmd = Chip.queue?.makeCommandBuffer() else { return }
            last = now; room.wait()
            let room = self.room
            cmd.addCompletedHandler { @Sendable _ in room.signal() }
            #if DEBUG
            Rehearsal.frame(now - was)
            #endif
            galaxy.lean = SIMD2(Double(hand.x) * 0.55, Double(hand.y) * -0.18); galaxy.step(dt, calm: Motion.calm)
            // The soft light is the most work, and while the galaxy only turns slowly it looks the same for a few pictures. The stars are always drawn anew.
            pictures += 1
            if let kit = Chip.kit, !galaxy.steady || pictures % 3 == 0 || drawn != drawableSize { galaxy.gas(kit, cmd, size: drawableSize, scale: scale) }
            // Made when the first one is needed. After the first start that is never.
            var count = 0
            if !sparks.isEmpty {
                if pipe == nil { pipe = Chip.sparks(); buffers = (0..<3).compactMap { _ in Chip.device?.makeBuffer(length: MemoryLayout<Sparks.Point>.stride * Sparks.most, options: .storageModeShared) } }
                turn = (turn + 1) % 3; if buffers.count == 3 { count = sparks.step(dt, galaxy, scale: Double(scale), into: buffers[turn].contents().assumingMemoryBound(to: Sparks.Point.self)) }
            }
            // As late as possible, so the screen never waits for a picture that isn't started.
            guard let pass = currentRenderPassDescriptor, let drawable = currentDrawable, let e = cmd.makeRenderCommandEncoder(descriptor: pass) else { cmd.commit(); return }
            if let kit = Chip.kit { galaxy.draw(kit, e, size: drawableSize, scale: scale) }
            if count > 0, let pipe {
                var size = SIMD2<Float>(Float(drawableSize.width), Float(drawableSize.height))
                e.setRenderPipelineState(pipe); e.setVertexBuffer(buffers[turn], offset: 0, index: 0); e.setVertexBytes(&size, length: 8, index: 1); e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: count)
            }
            e.endEncoding(); cmd.present(drawable); cmd.commit(); drawn = drawableSize
            if let f = first { first = nil; Task { f() } }
            pace(now)
        }
        /// How long it goes on turning when nobody touches it.
        private static let patience: Double = {
            #if DEBUG
            let t = UserDefaults.standard.double(forKey: "aphelion.nap"); if t > 0 { return t }
            #endif
            return 60
        }()
        /// As smooth as the screen can while something moves. Slower when it only turns, so it doesn't use the battery for nothing.
        private func pace(_ now: Double) {
            if sparks.busy || !galaxy.resting { rest = now }
            let save = ProcessInfo.processInfo.isLowPowerModeEnabled, nap = now - rest > (save ? 3 : galaxy.covered ? 1.5 : Self.patience)
            if nap != galaxy.drowsy { galaxy.drowsy = nap }
            if galaxy.asleep { Tilt.shared.stop() }
            let tired = ProcessInfo.processInfo.isLowPowerModeEnabled || [.serious, .critical].contains(ProcessInfo.processInfo.thermalState)
            let want = Motion.calm || galaxy.asleep ? 10 : now - rest < 1.2 ? (tired ? 60 : 120) : (now - rest < 12 || galaxy.hurried > 0.1) && !tired ? 60 : 30
            if preferredFramesPerSecond != want { preferredFramesPerSecond = want }
        }
    }
}
