// Aphelion's widgets for the desktop and Notification Center: the weather, the calendar and what you count down to.
// They know only what Aphelion wrote down for them, in a folder the two of them share.
import AppKit
import SwiftUI
import WidgetKit

// ── what Aphelion wrote down ──

struct Hour { let at: Date, warm: Double, sign: String }
struct Kept {
    var city = "", spot = "", unit = "C", zone = TimeZone.current, day24 = true, week = 1, accent = Color(red: 0.04, green: 0.52, blue: 1)
    /// Where to get a new forecast. Empty when only Aphelion itself may, because you go through Tor or look sites up privately.
    var server = ""
    var dates: [(day: Date, name: String)] = [], hours: [Hour] = [], got = Date.distantPast

    static var folder: URL? { (Bundle.main.object(forInfoDictionaryKey: "AphelionGroup") as? String).flatMap { FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: $0) } }
    static func read(_ from: URL? = folder?.appendingPathComponent("widgets.json")) -> Kept {
        var k = Kept()
        guard let from, let d = try? Data(contentsOf: from), let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any] else { return k }
        if let p = j["place"] as? [String: Any], let name = p["name"] as? String, let a = p["lat"] as? Double, let b = p["lon"] as? Double {
            k.city = name; k.spot = String(format: "%.2f,%.2f", a, b); k.zone = (p["tz"] as? String).flatMap { TimeZone(identifier: $0) } ?? .current
        }
        k.unit = j["unit"] as? String ?? "C"; k.day24 = j["h24"] as? Bool ?? true; k.week = j["week"] as? Int ?? 1; k.server = j["server"] as? String ?? ""
        if let c = j["accent"] as? [Double], c.count == 3 { k.accent = Color(red: c[0], green: c[1], blue: c[2]) }
        let f = DateFormatter(); f.locale = Locale(identifier: "en_US_POSIX"); f.dateFormat = "yyyy-MM-dd"
        k.dates = (j["dates"] as? [[String]] ?? []).compactMap { d in d.count == 2 ? f.date(from: d[0]).map { ($0, d[1]) } : nil }.sorted { $0.0 < $1.0 }
        k.hours = Kept.hours(j["forecast"]); k.got = Date(timeIntervalSince1970: j["got"] as? Double ?? 0)
        return k
    }
    static func hours(_ j: Any?) -> [Hour] {
        ((j as? [String: Any])?["hours"] as? [[Any]] ?? []).compactMap { h in
            guard h.count == 3, let t = h[0] as? Double, let w = h[1] as? Double, let s = h[2] as? String else { return nil }
            return Hour(at: Date(timeIntervalSince1970: t), warm: w, sign: s)
        }
    }
    func degrees(_ t: Double) -> String { "\(Int((unit == "F" ? t * 1.8 + 32 : t).rounded()))°" }
    /// Days from that day to the one you count down to.
    func left(_ d: Date, from now: Date) -> Int { let c = Calendar.current; return c.dateComponents([.day], from: c.startOfDay(for: now), to: c.startOfDay(for: d)).day ?? 0 }
}

/// Words and picture for a kind of weather, the same as on the home screen.
func kind(_ c: String) -> (String, String) {
    let night = c.contains("_night") || c.contains("_polartwilight"), b = String(c.split(separator: "_").first ?? "")
    let how = b.hasPrefix("heavy") ? "Heavy " : b.hasPrefix("light") ? "Light " : ""
    if b.contains("thunder") { return ("Thunder", "thunder") }
    for k in ["sleet", "snow", "rain"] where b.contains(k) { let w = how + k + (b.contains("showers") ? " showers" : ""); return (w.prefix(1).uppercased() + w.dropFirst(), k) }
    switch b {
    case "clearsky": return ("Clear", night ? "moon" : "sun")
    case "fair": return ("Mostly clear", night ? "moon" : "sun")
    case "partlycloudy": return ("Partly cloudy", night ? "partlynight" : "partly")
    case "fog": return ("Fog", "fog")
    default: return ("Cloudy", "cloud")
    }
}

// ── how it looks ──

let ink = Color(red: 0.97, green: 0.97, blue: 0.97), mid = Color(red: 0.82, green: 0.84, blue: 0.88), dim = Color(red: 0.54, green: 0.56, blue: 0.60), ground = Color(red: 0.031, green: 0.035, blue: 0.039)
let resources: URL? = Bundle.main.resourceURL
let ownFont: Bool = resources.map { CTFontManagerRegisterFontsForURL($0.appendingPathComponent("Aphelion.ttf") as CFURL, .process, nil) } ?? false
func type(_ size: CGFloat, _ w: Font.Weight = .regular) -> Font { ownFont ? .custom("Inter Variable", size: size).weight(w) : .system(size: size, weight: w) }
struct Sign: View {
    let name: String, size: CGFloat
    var body: some View {
        if let u = resources?.appendingPathComponent(name + ".svg"), let i = NSImage(contentsOf: u) { Image(nsImage: i).resizable().renderingMode(.template).frame(width: size, height: size) }
    }
}
struct Galaxy: View {
    var body: some View { GeometryReader { g in
        if let u = resources?.appendingPathComponent("galaxy.webp"), let i = NSImage(contentsOf: u) {
            Image(nsImage: i).resizable().aspectRatio(contentMode: .fill).frame(width: g.size.width * 1.5, height: g.size.height * 1.5).position(x: g.size.width * 0.66, y: g.size.height * 0.30).opacity(0.85)
        }
        LinearGradient(colors: [ground.opacity(0), ground.opacity(0.82)], startPoint: .top, endPoint: UnitPoint(x: 0.5, y: 0.72))
    } }
}
struct Hint: View {
    let sign: String, words: String
    var body: some View { VStack(alignment: .leading, spacing: 8) { Sign(name: sign, size: 24).foregroundStyle(dim); Spacer(minLength: 0); Text(words).font(type(13)).foregroundStyle(mid).fixedSize(horizontal: false, vertical: true) }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading) }
}

struct Moment: TimelineEntry { let date: Date, kept: Kept }

struct WeatherView: View {
    let m: Moment, family: WidgetFamily
    var hours: [Hour] { let h = m.kept.hours; let i = h.lastIndex { $0.at <= m.date } ?? 0; return Array(h.dropFirst(i)) }
    func clock(_ d: Date) -> String { let f = DateFormatter(); f.locale = Locale(identifier: "en_US"); f.timeZone = m.kept.zone; f.dateFormat = m.kept.day24 ? "HH" : "h a"; return f.string(from: d).lowercased() }
    var days: [(String, String, Double, Double)] {
        var c = Calendar.current; c.timeZone = m.kept.zone
        let f = DateFormatter(); f.timeZone = m.kept.zone; f.dateFormat = "EEEE"
        return Dictionary(grouping: hours) { c.startOfDay(for: $0.at) }.sorted { $0.key < $1.key }.map { d, l in
            let noon = l.min { abs(c.component(.hour, from: $0.at) - 13) < abs(c.component(.hour, from: $1.at) - 13) }!
            return (f.string(from: d), noon.sign, l.map(\.warm).min()!, l.map(\.warm).max()!)
        }
    }
    var body: some View {
        if m.kept.city.isEmpty { Hint(sign: "partly", words: "Choose a city on Aphelion’s home screen.") }
        else if let now = hours.first, m.date.timeIntervalSince(now.at) < 8 * 3600 {
            VStack(spacing: 14) {
                HStack(alignment: .top, spacing: 18) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(m.kept.city).font(type(13, .semibold)).foregroundStyle(ink).lineLimit(1)
                        Text(m.kept.degrees(now.warm)).font(type(44, .semibold)).tracking(-1.4).foregroundStyle(ink).padding(.top, 2)
                        Spacer(minLength: 0)
                        Sign(name: kind(now.sign).1, size: 20).foregroundStyle(mid)
                        Text(kind(now.sign).0).font(type(13)).foregroundStyle(mid).lineLimit(1).padding(.top, 5)
                        if let d = days.first { Text("\(m.kept.degrees(d.2)) to \(m.kept.degrees(d.3))").font(type(12)).foregroundStyle(dim).padding(.top, 1) }
                    }.frame(maxHeight: family == .systemLarge ? 132 : .infinity)
                    if family != .systemSmall {
                        Spacer(minLength: 0)
                        ForEach(Array(hours.enumerated().filter { $0.offset % 3 == 0 && $0.offset > 0 }.prefix(5)), id: \.offset) { _, h in
                            VStack(spacing: 10) { Text(clock(h.at)).font(type(12)).foregroundStyle(dim); Sign(name: kind(h.sign).1, size: 20).foregroundStyle(mid); Text(m.kept.degrees(h.warm)).font(type(13, .medium)).monospacedDigit().foregroundStyle(ink) }
                        }.frame(maxHeight: family == .systemLarge ? 132 : .infinity)
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
                if family == .systemLarge {
                    VStack(spacing: 0) { ForEach(Array(days.dropFirst().prefix(5).enumerated()), id: \.offset) { _, d in
                        HStack(spacing: 0) { Text(d.0).foregroundStyle(ink); Spacer(); Sign(name: kind(d.1).1, size: 18).foregroundStyle(mid); Text(m.kept.degrees(d.2)).foregroundStyle(dim).frame(width: 46, alignment: .trailing); Text(m.kept.degrees(d.3)).foregroundStyle(ink).frame(width: 46, alignment: .trailing) }
                            .font(type(13)).monospacedDigit().frame(maxHeight: .infinity)
                    } }
                }
            }
        } else { Hint(sign: "cloud", words: "Open Aphelion to get the weather in \(m.kept.city).") }
    }
}

struct CalendarView: View {
    let m: Moment, family: WidgetFamily
    var body: some View {
        let c = Calendar.current, first = c.date(from: c.dateComponents([.year, .month], from: m.date))!
        let lead = (c.component(.weekday, from: first) - 1 - m.kept.week + 7) % 7, count = c.range(of: .day, in: .month, for: m.date)!.count, today = c.component(.day, from: m.date)
        let marked = Set(m.kept.dates.filter { c.isDate($0.day, equalTo: m.date, toGranularity: .month) }.map { c.component(.day, from: $0.day) }), names = c.veryShortStandaloneWeekdaySymbols
        HStack(alignment: .top, spacing: 22) {
            if family == .systemMedium {
                VStack(alignment: .leading, spacing: 0) {
                    Text(m.date, format: .dateTime.weekday(.wide)).font(type(13, .semibold)).foregroundStyle(ink)
                    Text("\(today)").font(type(52, .semibold)).tracking(-2).foregroundStyle(ink).padding(.top, 2)
                    Spacer(minLength: 0)
                    if let d = m.kept.dates.first(where: { m.kept.left($0.day, from: m.date) >= 0 }) { Text(d.name).font(type(13)).foregroundStyle(mid).lineLimit(1); Text(until(m.kept.left(d.day, from: m.date))).font(type(12)).foregroundStyle(dim).padding(.top, 1) }
                }.frame(maxWidth: 120, maxHeight: .infinity, alignment: .leading)
            }
            VStack(alignment: .leading, spacing: 5) {
                Text(m.date, format: .dateTime.month(.wide)).font(type(13, .semibold)).foregroundStyle(ink).padding(.leading, 4)
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: 7), spacing: 0) {
                    ForEach(0..<7, id: \.self) { Text(names[($0 + m.kept.week) % 7]).font(type(9, .medium)).foregroundStyle(dim).frame(height: 14) }
                    // Numbers of their own, or the grid takes the first week for the letters above it.
                    ForEach(100..<(100 + lead + count), id: \.self) { i in
                        let d = i - 100 - lead + 1
                        ZStack {
                            if d == today { Circle().fill(m.kept.accent).frame(width: 18, height: 18) }
                            if d > 0 { Text("\(d)").font(type(10.5, d == today ? .semibold : .regular)).monospacedDigit().foregroundStyle(d == today ? .white : d < today ? dim : ink) }
                            if marked.contains(d) && d != today { Circle().fill(m.kept.accent).frame(width: 3, height: 3).offset(y: 8) }
                        }.frame(height: (lead + count) > 35 ? 17 : 19)
                    }
                }
            }.frame(maxWidth: .infinity)
        }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}
func until(_ n: Int) -> String { n == 0 ? "Today" : n == 1 ? "Tomorrow" : "In \(n) days" }

struct CountdownView: View {
    let m: Moment, family: WidgetFamily
    var body: some View {
        let l = m.kept.dates.filter { m.kept.left($0.day, from: m.date) >= 0 }
        if let d = l.first {
            let n = m.kept.left(d.day, from: m.date)
            HStack(alignment: .bottom, spacing: 20) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(n < 2 ? until(n) : "\(n)").font(type(n < 2 ? 28 : 52, .semibold)).tracking(n < 2 ? -0.8 : -2).foregroundStyle(ink).lineLimit(1).minimumScaleFactor(0.6)
                    Text(n < 2 ? d.name : "days to \(d.name)").font(type(13)).foregroundStyle(mid).lineLimit(2).padding(.top, n < 2 ? 4 : 0)
                }
                if family == .systemMedium && l.count > 1 {
                    Spacer(minLength: 0)
                    VStack(alignment: .trailing, spacing: 9) { ForEach(Array(l.dropFirst().prefix(2).enumerated()), id: \.offset) { _, x in
                        VStack(alignment: .trailing, spacing: 1) { Text(x.name).font(type(13)).foregroundStyle(ink).lineLimit(1); Text(until(m.kept.left(x.day, from: m.date))).font(type(12)).foregroundStyle(mid) }
                    } }
                }
            }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
        } else { Hint(sign: "calendar", words: "Click a day in the calendar on Aphelion’s home screen.") }
    }
}

// ── when they change ──

struct Days: TimelineProvider {
    func placeholder(in c: Context) -> Moment { Moment(date: .now, kept: Kept()) }
    func getSnapshot(in c: Context, completion: @escaping (Moment) -> Void) { completion(Moment(date: .now, kept: .read())) }
    /// One for each of the next days, so it is right after midnight too.
    func getTimeline(in c: Context, completion: @escaping (Timeline<Moment>) -> Void) {
        let k = Kept.read(), cal = Calendar.current, today = cal.startOfDay(for: .now)
        completion(Timeline(entries: [Moment(date: .now, kept: k)] + (1...6).compactMap { cal.date(byAdding: .day, value: $0, to: today) }.map { Moment(date: $0, kept: k) }, policy: .atEnd))
    }
}
struct Skies: TimelineProvider {
    func placeholder(in c: Context) -> Moment { Moment(date: .now, kept: Kept()) }
    func getSnapshot(in c: Context, completion: @escaping (Moment) -> Void) { completion(Moment(date: .now, kept: .read())) }
    /// One for each hour the forecast has. A new forecast comes about once an hour, and not at the same minute for everyone.
    func getTimeline(in c: Context, completion: @escaping (Timeline<Moment>) -> Void) {
        var k = Kept.read()
        let done = {
            let later = k.hours.map(\.at).filter { $0 > .now }.prefix(12).map { Moment(date: $0, kept: k) }
            completion(Timeline(entries: [Moment(date: .now, kept: k)] + later, policy: .after(.now + .random(in: 3000...4500))))
        }
        guard !k.spot.isEmpty, !k.server.isEmpty, Date.now.timeIntervalSince(k.got) > 2400, let u = URL(string: "\(k.server)/weather/\(k.spot)") else { return done() }
        URLSession(configuration: .ephemeral).dataTask(with: URLRequest(url: u, timeoutInterval: 15)) { d, r, _ in
            if (r as? HTTPURLResponse)?.statusCode == 200, let d { let h = Kept.hours(try? JSONSerialization.jsonObject(with: d)); if !h.isEmpty { k.hours = h } }
            done()
        }.resume()
    }
}

struct Shown<Content: View>: View {
    @Environment(\.widgetFamily) var family
    let galaxy: Bool, content: (WidgetFamily) -> Content
    var body: some View { content(family).containerBackground(for: .widget) { ZStack { ground; if galaxy { Galaxy() } } } }
}
struct WeatherWidget: Widget { var body: some WidgetConfiguration {
    StaticConfiguration(kind: "weather", provider: Skies()) { m in Shown(galaxy: false) { WeatherView(m: m, family: $0) } }
        .configurationDisplayName("Weather").description("The weather in the city you chose on Aphelion’s home screen.").supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
} }
struct CalendarWidget: Widget { var body: some WidgetConfiguration {
    StaticConfiguration(kind: "calendar", provider: Days()) { m in Shown(galaxy: false) { CalendarView(m: m, family: $0) } }
        .configurationDisplayName("Calendar").description("This month, with the days you count down to.").supportedFamilies([.systemSmall, .systemMedium])
} }
struct CountdownWidget: Widget { var body: some WidgetConfiguration {
    StaticConfiguration(kind: "countdown", provider: Days()) { m in Shown(galaxy: true) { CountdownView(m: m, family: $0) } }
        .configurationDisplayName("Countdown").description("How long until the days you chose on Aphelion’s home screen.").supportedFamilies([.systemSmall, .systemMedium])
} }

#if !PICTURES
@main struct AphelionWidgets: WidgetBundle { var body: some Widget { WeatherWidget(); CalendarWidget(); CountdownWidget() } }
#endif
