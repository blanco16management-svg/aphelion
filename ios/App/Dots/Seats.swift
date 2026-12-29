import CoreGraphics

/// The places you see the galaxy from, on the home screen and on the way through the first start.
struct Seats {
    let size: CGSize, top: CGFloat, bottom: CGFloat
    /// The words on the home screen need more room, so the galaxy goes up a little.
    var lift: CGFloat = 0
    private var w: Double { Double(size.width) }
    private var h: Double { Double(size.height) }
    private var wide: Bool { size.width > size.height * 1.15 }
    /// What the galaxy's size is measured in, and where its middle lies. On its side, the phone has the galaxy on the left and the words on the right.
    private var u: Double { wide ? h * 0.92 : min(w, h * 0.50) }
    private func at(_ y: Double) -> CGPoint { wide ? CGPoint(x: w * 0.27, y: h * 0.47) : CGPoint(x: w / 2, y: h * y) }
    /// A quiet place for the words, from and to a part of the height.
    private func words(_ a: Double, _ b: Double) -> CGRect { wide ? CGRect(x: w * 0.50, y: 0, width: w * 0.5, height: h) : CGRect(x: 0, y: h * a, width: w, height: h * (b - a)) }

    /// Large and tilted, with the words in the dark below it.
    var home: Seat { var s = Seat(); s.above = 0.52; s.around = 0.5; s.roll = -0.16; s.far = 170; s.zoom = u * 0.0061; s.spot = at(0.300); s.words = words(0.555, 0.775); s.calm = 0.8; if !wide { s.spot.y -= Double(lift) * 0.62; s.zoom *= 1 - Double(lift) / h * 0.7; s.words.origin.y -= lift; s.words.size.height += lift }; return s }
    /// It steps back while you type.
    var typing: Seat { var s = home; s.far = 230; s.zoom *= 0.80; s.above = 0.40; s.gas = 0.12; s.stars = 0.20; s.sky = 0.5; s.spot.y -= 18; return s }
    /// You dive into it while you wait for a page.
    var leaving: Seat { var s = home; s.far = 84; s.zoom *= 2.1; s.above = 0.64; s.around += 0.35; s.gas = 0.62; s.calm = 0; return s }
    /// Private: low as a horizon, and without its colors.
    var quiet: Seat { var s = Seat(); s.above = 0.09; s.around = 0.10; s.far = 175; s.zoom = max(w, h * 0.46) * 0.0060; s.spot = CGPoint(x: w / 2, y: h * (wide ? 0.86 : 0.815)); s.color = 0; s.gas = 0.10; s.stars = 0.5; return s }
    /// Straight above the logo, exactly where iOS shows it while the app starts.
    func logo(_ to: Seat) -> Seat { var s = to; s.above = .pi / 2; s.around = 0; s.roll = 0; s.gas = 0; s.sky = 0; s.calm = 0; s.spot = CGPoint(x: w / 2, y: h / 2); return s }

    // MARK: The first start

    /// All of it, still without light.
    var hello: Seat { var s = Seat(); s.above = 0.60; s.around = 0.5; s.far = 170; s.zoom = u * 0.0062; s.spot = at(0.29); s.roll = -0.16; s.words = words(0.52, 0.84); s.calm = 0.8; return s }
    /// Close to the middle, which lights up.
    var engine: Seat { var s = Seat(); s.above = 0.30; s.around = 1.35; s.far = 74; s.zoom = u * 0.0118; s.spot = at(0.190); s.roll = 0.10; s.words = words(0.31, 0.95); s.calm = 0.9; return s }
    /// Over the arms, where the stars from the bar land.
    var arms: Seat { var s = Seat(); s.above = 0.74; s.around = 2.5; s.far = 150; s.zoom = u * 0.0062; s.spot = at(0.200); s.roll = -0.10; s.words = words(0.360, 0.95); s.calm = 0.9; return s }
    /// All of it from the side, with the junk that is in the way.
    var guarded: Seat { var s = Seat(); s.above = 0.62; s.around = 3.3; s.far = 210; s.zoom = u * 0.0047; s.spot = at(0.275); s.roll = 0.14; s.words = words(0.470, 0.90); s.calm = 0.85; return s }
    /// So far out that a ring fits around it.
    var lock: Seat { var s = Seat(); s.above = 0.50; s.around = 4.2; s.far = 240; s.zoom = u * 0.0039; s.spot = at(0.30); s.roll = -0.20; s.words = words(0.50, 0.84); s.calm = 0.8; return s }
    /// Nearly as on the home screen, so you see what you choose.
    var look: Seat { var s = Seat(); s.above = 0.56; s.around = 5.6; s.far = 170; s.zoom = u * 0.0060; s.spot = at(0.285); s.roll = -0.14; s.words = words(0.510, 0.92); s.calm = 0.8; return s }

    /// A little from above, all of it lit.
    var name: Seat { var s = Seat(); s.above = 0.72; s.around = 6.6; s.far = 190; s.zoom = u * 0.0058; s.spot = at(0.29); s.roll = 0.12; s.words = words(0.52, 0.84); s.calm = 0.8; return s }

    /// From one place to the next: you dive closer on the way, and lean into the curve.
    static func way(_ all: [Seat], _ x: Double) -> Seat {
        let x = min(Double(all.count - 1) + 0.3, max(-0.3, x)), i = min(all.count - 2, max(0, Int(x.rounded(.down)))), f = x - Double(i), a = all[i].list, b = all[i + 1].list
        var s = Seat(); s.list = zip(a, b).map { $0 + ($1 - $0) * f }
        guard f > 0, f < 1 else { return s }
        let k = sin(f * .pi), dive = k * k; s.far *= 1 - 0.62 * dive; s.zoom *= 1 + 0.95 * dive; s.above *= 1 - 0.45 * dive; s.roll += (i % 2 == 0 ? 0.26 : -0.26) * dive; return s
    }
    var all: [(String, Seat)] { [("home", home), ("typing", typing), ("leaving", leaving), ("quiet", quiet), ("hello", hello), ("engine", engine), ("arms", arms), ("guarded", guarded), ("lock", lock), ("look", look), ("name", name)] }
}
