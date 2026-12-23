import CoreGraphics

/// The pictures stand still and nobody touches them, so these do nothing here.
enum Motion { static let calm = false }
enum Feel { static func touch(_ s: CGFloat = 0) {}; static func step() {} }
