import SwiftUI
import UserNotifications

/// What was stopped in the last seven days, and in all. Counted on this iPhone, and never from private tabs.
struct ReportPanel: View {
    let browser: Browser
    @State private var chosen: Int?
    @State private var refused = false
    @State private var here = false
    var body: some View {
        let p = browser.prefs, days = p.days(), n = chosen.map { days[$0].count } ?? p.week
        VStack(spacing: 0) {
            Head("Privacy report")
            ScrollView {
                VStack(spacing: 0) {
                    VStack(spacing: 6) {
                        Text(n.formatted()).inter(64, 590).monospacedDigit().lineLimit(1).minimumScaleFactor(0.5).contentTransition(.numericText(value: Double(n)))
                        Text("\(n == 1 ? "ad or tracker" : "ads and trackers") blocked\n\(chosen.map { Self.when(days[$0].date) } ?? "in the last 7 days")").inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(4).contentTransition(.opacity)
                    }.dynamicTypeSize(...DynamicTypeSize.accessibility1).accessibilityElement(children: .combine).padding(.top, 14)
                    bars(days).padding(.top, 38)
                    Text("\(p.total.formatted()) since \(p.since.formatted(.dateTime.day().month(.wide).year()))").inter(17, 400, Look.mid).multilineTextAlignment(.center).padding(.top, 30)
                    Toggle(isOn: Binding { p.weekly } set: { weekly($0) }) { Text("Tell me once a week").inter(17); Text("A notification on Sunday evening.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68).padding(.top, 34)
                    if refused {
                        Text("Notifications are turned off for Aphelion in the iPhone’s settings.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(3)
                        Button("Open settings") { if let u = URL(string: UIApplication.openNotificationSettingsURLString) { UIApplication.shared.open(u) } }.buttonStyle(MainButton(small: true)).padding(.top, 14)
                    }
                    Text("Counted on this iPhone and sent to no one.\nPrivate tabs are not counted.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(4).padding(.top, 26).padding(.bottom, 30)
                }.padding(.horizontal, 26).frame(maxWidth: .infinity)
            }.scrollIndicators(.hidden).scrollBounceBehavior(.basedOnSize).modifier(Pulls())
        }
        .task { withAnimation(Motion.slow) { here = true }; if p.weekly, await !Weekly.allowed() { p.weekly = false; refused = true } }
    }
    /// One for each day. Press one, and the number above is that day's.
    private func bars(_ days: [Prefs.Day]) -> some View {
        let most = max(1, days.map(\.count).max() ?? 1)
        return HStack(alignment: .bottom, spacing: 0) {
            ForEach(Array(days.enumerated()), id: \.offset) { i, d in
                let on = chosen == i, tall = 6 + 104 * CGFloat(d.count) / CGFloat(most)
                Button { Feel.step(); withAnimation(Motion.quick) { chosen = on ? nil : i } } label: {
                    VStack(spacing: 12) {
                        Capsule().fill(on || chosen == nil && d.count > 0 ? Look.text : Look.raised).frame(width: 6, height: here || Motion.calm ? tall : 6)
                        Text(d.date.formatted(.dateTime.weekday(.narrow))).inter(13, 400, on ? Look.text : Look.dim).dynamicTypeSize(...DynamicTypeSize.xxLarge)
                    }.frame(maxWidth: .infinity, minHeight: 142, alignment: .bottom).contentShape(.rect)
                }.buttonStyle(Quiet()).accessibilityLabel(d.date.formatted(.dateTime.weekday(.wide))).accessibilityValue("\(d.count) blocked").accessibilityAddTraits(on ? .isSelected : [])
            }
        }.frame(maxWidth: 340)
    }
    private static func when(_ d: Date) -> String { Calendar.current.isDateInToday(d) ? "today" : Calendar.current.isDateInYesterday(d) ? "yesterday" : "on \(d.formatted(.dateTime.weekday(.wide)))" }
    private func weekly(_ on: Bool) {
        guard on else { withAnimation(Motion.quick) { refused = false; browser.prefs.weekly = false }; Weekly.stop(); return }
        Task { let ok = await Weekly.ask(); withAnimation(Motion.quick) { browser.prefs.weekly = ok; refused = !ok }; if ok { Feel.step(); await Weekly.plan(browser.prefs) } }
    }
}

/// The notification on Sunday evening. The iPhone shows it by itself. There is no server, and nothing is sent.
enum Weekly {
    private static let name = "weekly"
    private static var center: UNUserNotificationCenter { .current() }
    static func ask() async -> Bool { (try? await center.requestAuthorization(options: [.alert])) ?? false }
    static func allowed() async -> Bool { await center.notificationSettings().authorizationStatus == .authorized }
    static func stop() { center.removePendingNotificationRequests(withIdentifiers: [name]); center.removeDeliveredNotifications(withIdentifiers: [name]) }

    /// The next Sunday at six in the evening.
    static func next(after d: Date, _ c: Calendar = .current) -> Date { c.nextDate(after: d, matching: DateComponents(hour: 18, minute: 0, weekday: 1), matchingPolicy: .nextTime) ?? d.addingTimeInterval(7 * 86400) }
    /// Nothing is blocked while Aphelion is closed. So what it knows when you leave is also right on Sunday, and each time you leave it is written down again.
    static func words(_ n: Int) -> (String, String)? { n == 0 ? nil : ("\(n.formatted()) \(n == 1 ? "ad or tracker" : "ads and trackers") blocked", "In the last 7 days. Tap for your privacy report.") }
    static func plan(_ p: Prefs, now: Date = .now) async {
        center.removePendingNotificationRequests(withIdentifiers: [name])
        let at = next(after: now)
        guard p.weekly, let w = words(p.week(at)) else { return }
        let c = UNMutableNotificationContent(); c.title = w.0; c.body = w.1; c.interruptionLevel = .passive
        try? await center.add(UNNotificationRequest(identifier: name, content: c, trigger: UNCalendarNotificationTrigger(dateMatching: Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: at), repeats: false)))
    }
}

extension AppDelegate: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(_ c: UNUserNotificationCenter, didReceive r: UNNotificationResponse) async { await Door.open(.report) }
    nonisolated func userNotificationCenter(_ c: UNUserNotificationCenter, willPresent n: UNNotification) async -> UNNotificationPresentationOptions { [] }
}
