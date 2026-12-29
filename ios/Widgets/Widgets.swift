import AppIntents
import SwiftUI
import WidgetKit

@main struct Widgets: WidgetBundle { var body: some Widget { SearchWidget(); PrivateWidget(); SpeedWidget(); GalaxyWidget(); SearchControl(); TabControl(); PrivateControl(); SpeedControl() } }

// MARK: Home Screen and Lock Screen

nonisolated struct Still: TimelineEntry, Sendable { let date = Date.now }
/// These never change, so iOS draws them once and they cost no battery.
nonisolated struct Once: TimelineProvider {
    func placeholder(in c: Context) -> Still { Still() }
    func getSnapshot(in c: Context, completion: @escaping (Still) -> Void) { completion(Still()) }
    func getTimeline(in c: Context, completion: @escaping (Timeline<Still>) -> Void) { completion(Timeline(entries: [Still()], policy: .never)) }
}

struct SearchWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "se.aphelion.search", provider: Once()) { _ in Front(door: .search, title: "Search", icon: "search", sky: "SkySmall") }
            .configurationDisplayName("Search").description("Opens Aphelion, ready to type.").supportedFamilies([.systemSmall, .systemMedium, .accessoryCircular, .accessoryInline]).contentMarginsDisabled()
    }
}
struct PrivateWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "se.aphelion.private", provider: Once()) { _ in Front(door: .hidden, title: "Private tab", icon: "lock", sky: "SkyPrivate") }
            .configurationDisplayName("Private tab").description("Opens a new private tab.").supportedFamilies([.systemSmall, .accessoryCircular, .accessoryInline]).contentMarginsDisabled()
    }
}
struct SpeedWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "se.aphelion.speed", provider: Once()) { _ in Front(door: .speed, title: "Speed test", icon: "speed", sky: "SkySmall") }
            .configurationDisplayName("Speed test").description("Tests how fast your internet is.").supportedFamilies([.systemSmall, .accessoryCircular, .accessoryInline]).contentMarginsDisabled()
    }
}
/// Only the galaxy, two tiles wide on the Lock Screen. It opens Aphelion.
struct GalaxyWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "se.aphelion.galaxy", provider: Once()) { _ in
            // iOS keeps 7 points free on every side here, even without margins. The galaxy fades out by itself, so it may use them.
            Image("SkyLock").resizable().scaledToFit().padding(-7).frame(maxWidth: .infinity, maxHeight: .infinity).accessibilityLabel("Aphelion").containerBackground(for: .widget) { Color.clear }
        }
        .configurationDisplayName("Galaxy").description("Just the galaxy. Opens Aphelion.").supportedFamilies([.accessoryRectangular]).contentMarginsDisabled()
    }
}

struct Front: View {
    let door: Door, title: String, icon: String, sky: String
    @Environment(\.widgetFamily) private var family
    var body: some View {
        Group {
            switch family {
            case .accessoryCircular: ZStack { AccessoryWidgetBackground(); Icon(icon, 28) }.accessibilityLabel(title)
            case .accessoryInline: Text("\(title) in Aphelion")
            case .systemMedium: wide
            default: Text(title).inter(17, 560).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom).padding(.bottom, 17)
            }
        }
        .widgetURL(door.url)
        .containerBackground(for: .widget) { ZStack { Look.bg; Image(family == .systemMedium ? "SkyWide" : sky).resizable().scaledToFill() } }
    }
    private var wide: some View {
        VStack(spacing: 6) {
            Link(destination: Door.search.url) { Text("Search or type a site").inter(16, 400, Look.mid).frame(maxWidth: .infinity).frame(height: 48).background(Look.raised.opacity(0.86), in: .capsule) }
            HStack(spacing: 0) {
                Link(destination: Door.tab.url) { Text("New tab").inter(15, 510).frame(maxWidth: .infinity, maxHeight: .infinity).contentShape(.rect) }
                Link(destination: Door.hidden.url) { Text("Private tab").inter(15, 510).frame(maxWidth: .infinity, maxHeight: .infinity).contentShape(.rect) }
            }.frame(height: 40)
            Spacer(minLength: 0)
        }.padding(.horizontal, 18).padding(.top, 18)
    }
}

// MARK: Control Center, the Lock Screen's corners and the Action button

struct SearchControl: ControlWidget {
    var body: some ControlWidgetConfiguration { StaticControlConfiguration(kind: "se.aphelion.control.search") { ControlWidgetButton(action: SearchIntent()) { Label("Search", image: "aphelion.search") } }.displayName("Search").description("Opens Aphelion, ready to type.") }
}
struct TabControl: ControlWidget {
    var body: some ControlWidgetConfiguration { StaticControlConfiguration(kind: "se.aphelion.control.tab") { ControlWidgetButton(action: TabIntent()) { Label("New tab", image: "aphelion.tab") } }.displayName("New tab").description("Opens a new tab in Aphelion.") }
}
struct PrivateControl: ControlWidget {
    var body: some ControlWidgetConfiguration { StaticControlConfiguration(kind: "se.aphelion.control.private") { ControlWidgetButton(action: PrivateIntent()) { Label("Private tab", image: "aphelion.private") } }.displayName("New private tab").description("Opens a new private tab in Aphelion.") }
}
struct SpeedControl: ControlWidget {
    var body: some ControlWidgetConfiguration { StaticControlConfiguration(kind: "se.aphelion.control.speed") { ControlWidgetButton(action: SpeedIntent()) { Label("Speed test", image: "aphelion.speed") } }.displayName("Speed test").description("Tests how fast your internet is.") }
}
