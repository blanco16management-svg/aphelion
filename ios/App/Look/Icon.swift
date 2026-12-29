import SwiftUI

/// Aphelion's own icons, the same shapes as on the desktop: things are solid, actions are lines.
struct Icon: View {
    let name: String, size: CGFloat
    init(_ name: String, _ size: CGFloat = 22) { self.name = name; self.size = size }
    var body: some View {
        ZStack {
            ForEach(Array(Self.parts(name).enumerated()), id: \.offset) { _, p in
                let shape = Scaled(path: p.path)
                if p.fill { shape.fill() } else { shape.stroke(style: StrokeStyle(lineWidth: 1.8 * size / 20, lineCap: .round, lineJoin: .round)) }
            }
        }
        .frame(width: size, height: size).accessibilityHidden(true)
    }

    private nonisolated struct Scaled: Shape {
        let path: Path
        func path(in r: CGRect) -> Path { path.applying(.init(scaleX: r.width / 20, y: r.height / 20)) }
    }

    struct Part { let fill: Bool, path: Path }
    private static var made: [String: [Part]] = [:]
    /// Only iPhone needs this one, so it is drawn here: the desktop's download arrow, pointing up.
    static let own = ["desktop": "! M 4.8 3.2 L 15.2 3.2 C 16.8 3.2 17.8 4.2 17.8 5.8 L 17.8 11 C 17.8 12.6 16.8 13.6 15.2 13.6 L 4.8 13.6 C 3.2 13.6 2.2 12.6 2.2 11 L 2.2 5.8 C 2.2 4.2 3.2 3.2 4.8 3.2 Z ~ M 7 16.6 L 13 16.6",
        "size": "~ M 2 15.6 L 6.7 4 L 11.4 15.6 M 3.6 11.8 L 9.8 11.8 M 12.8 15.6 L 15.5 9 L 18.2 15.6 M 13.7 13.4 L 17.3 13.4", "minus": "~ M 4 10 L 16 10",
        "share": "~ M 10 11.8 L 10 3.4 M 6.2 7 L 10 3.2 L 13.8 7 M 3.4 13 L 3.4 13.8 C 3.4 15.5 4.5 16.6 6.2 16.6 L 13.8 16.6 C 15.5 16.6 16.6 15.5 16.6 13.8 L 16.6 13"]

    static func parts(_ name: String) -> [Part] {
        if let p = made[name] { return p }
        let p = read(own[name] ?? IconData.all[name] ?? "")
        made[name] = p
        return p
    }

    static func read(_ text: String) -> [Part] {
        var out: [Part] = [], fill = false, path = Path(), words = text.split(separator: " ").makeIterator()
        func n() -> CGFloat { words.next().flatMap { Double($0) } ?? 0 }
        func p() -> CGPoint { let x = n(); return CGPoint(x: x, y: n()) }
        func end() { if !path.isEmpty { out.append(Part(fill: fill, path: path)) }; path = Path() }
        while let w = words.next() {
            switch w {
            case "!": end(); fill = true
            case "~": end(); fill = false
            case "M": path.move(to: p())
            case "L": path.addLine(to: p())
            case "C": let a = p(), b = p(); path.addCurve(to: p(), control1: a, control2: b)
            case "Z": path.closeSubpath()
            default: break
            }
        }
        end()
        return out
    }
}
