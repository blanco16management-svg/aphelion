import simd

/// The colors the galaxy can have. A real one is blue where stars are young, warm in the middle where they are old, and pink where new ones are born.
/// Each tone says what those three turn into, and everything in between follows.
enum Tone: String, CaseIterable, Identifiable {
    case blue, purple, green, red, silver
    var id: String { rawValue }
    var name: String { switch self { case .blue: "Blue"; case .purple: "Purple"; case .green: "Green"; case .red: "Red"; case .silver: "Silver" } }
    private var three: [SIMD3<Double>] {
        switch self {
        case .blue: [[0.16, 0.38, 1.00], [1.00, 0.66, 0.34], [1.00, 0.13, 0.30]]
        case .purple: [[0.44, 0.17, 1.00], [1.00, 0.58, 0.62], [1.00, 0.14, 0.72]]
        case .green: [[0.05, 0.62, 0.50], [0.98, 0.84, 0.42], [0.22, 0.52, 1.00]]
        case .red: [[1.00, 0.20, 0.12], [1.00, 0.70, 0.36], [1.00, 0.12, 0.46]]
        case .silver: [[0.36, 0.44, 0.60], [0.92, 0.80, 0.68], [0.78, 0.56, 0.62]]
        }
    }
    /// Turns every color of the blue galaxy into the one of this tone.
    var matrix: simd_double3x3 { if self == .blue { return matrix_identity_double3x3 }; let a = Tone.blue.three, b = three; return simd_double3x3(b[0], b[1], b[2]) * simd_double3x3(a[0], a[1], a[2]).inverse }
    /// The same three as bright light, for the line around the island: the middle, the arms and the clouds.
    var inks: [SIMD3<Float>] { let m = matrix; return [[1.0, 0.80, 0.52], [0.46, 0.62, 1.0], [1.0, 0.46, 0.60]].map { (c: SIMD3<Double>) in let q = simd_max(m * c, SIMD3(repeating: 0)), k = max(q.x, q.y, q.z, 0.001); return SIMD3<Float>(q / k) } }
}
