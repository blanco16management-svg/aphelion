import SwiftUI

/// Days until something. Kept as a day in the calendar, so it is right in every time zone.
nonisolated struct Countdown: Codable, Equatable, Sendable {
    var name: String, year: Int, month: Int, day: Int
    init(name: String, date: Date) { let c = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: date); self.name = name; year = c.year!; month = c.month!; day = c.day! }
    var date: Date { Calendar(identifier: .gregorian).date(from: DateComponents(year: year, month: month, day: day)) ?? .now }
    func left(_ now: Date = .now) -> Int { let c = Calendar(identifier: .gregorian); return c.dateComponents([.day], from: c.startOfDay(for: now), to: c.startOfDay(for: date)).day ?? 0 }
    /// The number, and what stands under it.
    func words(_ now: Date = .now) -> (String, String) {
        let n = left(now), days = abs(n) == 1 ? "day" : "days"
        if n == 0 { return ("Today", name) }
        return (abs(n).formatted(), n > 0 ? name.isEmpty ? "\(days) left" : "\(days) until\n\(name)" : name.isEmpty ? "\(days) ago" : "\(days) since\n\(name)")
    }
}

/// Under the favorites, if you want them: the days until something, and how much was stopped.
struct Figures: View {
    let browser: Browser
    @Binding var counting: Bool
    @State private var span = 0
    /// Goes up when a new day begins, so nothing stays from yesterday.
    @State private var dawn = 0
    var body: some View {
        let p = browser.prefs
        HStack(alignment: .top, spacing: 12) {
            if let c = p.countdown {
                let w = c.words()
                Button { counting = true } label: { one(w.0, w.1) }.buttonStyle(Quiet()).accessibilityElement(children: .combine)
                    .contextMenu { Button("Edit") { counting = true }; Button("Remove", role: .destructive) { withAnimation(Motion.move) { p.countdown = nil } } }.transition(.opacity)
            }
            if p.numbers {
                let n = [p.today, p.week, p.total][span], when = ["today", "in the last 7 days", "since \(p.since.formatted(.dateTime.day().month(.wide)))"][span]
                Button { Feel.step(); withAnimation(Motion.move) { span = (span + 1) % 3 } } label: { one(n.formatted(), "ads and trackers\nstopped \(when)", Double(n)) }.buttonStyle(Quiet()).accessibilityElement(children: .combine).accessibilityHint("Shows more days")
                    .contextMenu { Button("Privacy report") { browser.panel = .report }; Button("Remove", role: .destructive) { withAnimation(Motion.move) { p.numbers = false } } }.transition(.opacity)
            }
        }
        .id(dawn).onReceive(NotificationCenter.default.publisher(for: .NSCalendarDayChanged).receive(on: RunLoop.main)) { _ in dawn += 1 }
    }
    private func one(_ a: String, _ b: String, _ n: Double = 0) -> some View {
        VStack(spacing: 3) {
            Text(a).inter(34, 590).monospacedDigit().lineLimit(1).minimumScaleFactor(0.6).contentTransition(.numericText(value: n))
            Text(b).inter(13, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(2).lineLimit(3).contentTransition(.opacity)
        }.dynamicTypeSize(...DynamicTypeSize.accessibility1).frame(maxWidth: .infinity).contentShape(.rect)
    }
}

/// What you count down to.
struct CountdownPanel: View {
    let browser: Browser
    @State private var name = ""
    @State private var date = Date.now.addingTimeInterval(30 * 86400)
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        let old = browser.prefs.countdown
        VStack(spacing: 12) {
            Text("Countdown").inter(22, 590).padding(.bottom, 6)
            TextField("", text: $name, prompt: Text("Name, like Summer break").foregroundStyle(Look.dim)).submitLabel(.done).box()
            DatePicker("Day", selection: $date, in: Date.now..., displayedComponents: .date).datePickerStyle(.wheel).labelsHidden().frame(height: 170).clipped()
            Button("Save") { withAnimation(Motion.move) { browser.prefs.countdown = Countdown(name: name.trimmingCharacters(in: .whitespaces), date: date) }; Feel.touch(); dismiss() }.buttonStyle(MainButton())
            if old != nil { Button("Remove") { withAnimation(Motion.move) { browser.prefs.countdown = nil }; dismiss() }.buttonStyle(Quiet(44)).inter(17, 400, Look.dim) }
        }
        .padding(.horizontal, 26).padding(.top, 30).frame(maxWidth: Look.column).frame(maxHeight: .infinity, alignment: .top)
        .presentationDetents([.height(old == nil ? 410 : 462)]).presentationBackground(Look.card).preferredColorScheme(.dark)
        .onAppear { if let old { name = old.name; date = max(.now, old.date) } }
    }
}
