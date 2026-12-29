import SwiftUI
import UIKit.UIGestureRecognizerSubclass

/// What the bar and the panels are made of: one calm dark color. Nothing shines, and nothing has to be blurred for it, so it costs next to nothing while it moves.
struct Plate<S: Shape>: ViewModifier {
    let shape: S
    func body(content: Content) -> some View { content.background { shape.fill(Look.plate).allowsHitTesting(false) } }
}

/// The white piece on the bar: the number of your tabs, and the plus among all tabs.
struct Knob: View {
    let corner: CGFloat
    var body: some View { RoundedRectangle(cornerRadius: corner, style: .continuous).fill(Look.text) }
}

extension View {
    /// Hides it from VoiceOver while you can't see it. In a box of its own, because "not hidden" would also count for everything that is hidden inside it.
    func veiled(_ on: Bool) -> some View { accessibilityElement(children: .contain).accessibilityHidden(on) }
    func plate(_ s: some Shape = Capsule()) -> some View { modifier(Plate(shape: s)) }
}

// MARK: Your finger

/// Where your finger went down on the bar.
@Observable final class Finger {
    private(set) var on = false
    private(set) var start = CGPoint.zero
    func move(_ p: CGPoint?) { if let p { if !on { start = p; on = true } } else if on { on = false } }
}

/// Watches a finger without ever taking a touch away from anything.
struct Watch: UIGestureRecognizerRepresentable {
    let finger: Finger
    func makeUIGestureRecognizer(context: Context) -> Watcher { let w = Watcher(); w.finger = finger; w.delegate = w; w.cancelsTouchesInView = false; w.delaysTouchesEnded = false; return w }
    final class Watcher: UIGestureRecognizer, UIGestureRecognizerDelegate {
        weak var finger: Finger?
        override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent) { finger?.move(t.first?.location(in: nil)) }
        override func touchesEnded(_ t: Set<UITouch>, with e: UIEvent) { finger?.move(nil); state = .failed }
        override func touchesCancelled(_ t: Set<UITouch>, with e: UIEvent) { finger?.move(nil); state = .failed }
        override func reset() { finger?.move(nil) }
        func gestureRecognizer(_ a: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith b: UIGestureRecognizer) -> Bool { true }
    }
}

/// One piece of the bar. It gives way under your finger.
struct Piece: ViewModifier {
    let finger: Finger
    /// How far it gives way. Large pieces less than small ones.
    let give: CGFloat
    /// Where it is on the screen. Nothing has to be drawn again when only that changes.
    final class Place { var rect = CGRect.zero }
    @State private var place = Place()
    func body(content: Content) -> some View {
        let on = finger.on && !Motion.calm && place.rect.insetBy(dx: -4, dy: -4).contains(finger.start)
        content.plate()
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { [place, finger] in if !finger.on { place.rect = $0 } }
            .scaleEffect(on ? give : 1).animation(on ? .easeOut(duration: 0.11) : .smooth(duration: 0.38), value: on)
    }
}
