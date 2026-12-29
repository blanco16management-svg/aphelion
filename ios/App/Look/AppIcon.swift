import SwiftUI

/// The app icons you can choose between. Four of them only show up in their own time of the year.
enum AppIcon: String, CaseIterable, Identifiable {
    case logo, galaxy, light, eclipse, nebula, chrome, christmas, newYear, summer, halloween
    var id: String { rawValue }
    var name: String {
        switch self { case .logo: "Aphelion"; case .galaxy: "Galaxy"; case .light: "Light"; case .eclipse: "Eclipse"; case .nebula: "Nebula"; case .chrome: "Chrome"; case .christmas: "Christmas"; case .newYear: "New Year"; case .summer: "Summer"; case .halloween: "Halloween" }
    }
    /// What iOS calls it. The galaxy has the colors of the one on your home screen.
    func file(_ t: Tone) -> String? {
        switch self { case .logo: nil; case .galaxy: "Galaxy-\(t.rawValue)"; case .newYear: "NewYear"; default: rawValue.prefix(1).uppercased() + rawValue.dropFirst() }
    }
    func picture(_ t: Tone) -> String { "Icon-\(file(t) ?? "AppIcon")" }
    init?(file: String?) {
        guard let file else { self = .logo; return }
        guard let f = Self.allCases.first(where: { f in Tone.allCases.contains { f.file($0) == file } }) else { return nil }; self = f
    }

    /// Whether it's the time for it. South of the equator summer is around Christmas.
    func fits(_ d: Date, _ c: Calendar = .current, south: Bool = AppIcon.south) -> Bool {
        let m = c.component(.month, from: d), n = c.component(.day, from: d), day = m * 100 + n
        switch self {
        case .christmas: return day >= 1201 || day <= 106
        case .newYear: return day >= 1226 || day <= 110
        case .halloween: return (1015...1102).contains(day)
        case .summer: return south ? m == 12 || m <= 2 : (6...8).contains(m)
        default: return true
        }
    }
    static var south: Bool { ["AU", "NZ", "ZA", "AR", "CL", "UY", "PY", "BO", "PE", "BR", "ZW", "NA", "BW", "MZ", "MG"].contains(Locale.current.region?.identifier ?? "") }
    /// The ones of the season first, right after the logo. The one you have stays, also when its time is over.
    static func shown(_ d: Date = .now, worn: AppIcon) -> [AppIcon] {
        let now = allCases.filter { $0.fits(d) || $0 == worn }, season: [AppIcon] = [.christmas, .newYear, .summer, .halloween]
        return [.logo] + now.filter(season.contains) + now.filter { $0 != .logo && !season.contains($0) }
    }
}

/// Which icon the app has now. iOS keeps it, and shows a message of its own when it changes.
@Observable final class Wardrobe {
    static let shared = Wardrobe()
    private(set) var worn = AppIcon(file: UIApplication.shared.alternateIconName) ?? .logo
    @ObservationIgnored private var busy = false
    func wear(_ f: AppIcon, _ t: Tone) {
        let file = f.file(t); worn = f
        guard UIApplication.shared.supportsAlternateIcons, !busy, UIApplication.shared.alternateIconName != file else { return }
        busy = true
        Task {
            do { try await UIApplication.shared.setAlternateIconName(file) } catch { worn = AppIcon(file: UIApplication.shared.alternateIconName) ?? .logo }
            busy = false
            // You may have chosen another one while iOS was busy.
            if worn != f { wear(worn, Galaxy.tone) }
        }
    }
    /// The galaxy got other colors, and the icon follows.
    func follow(_ t: Tone) { if worn == .galaxy { wear(.galaxy, t) } }
}
