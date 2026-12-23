import SwiftUI
import QuickLook

/// Everything for this page, and the rest of Aphelion below it.
struct MenuPanel: View {
    let browser: Browser, stage: Stage
    @State private var high: CGFloat = 420
    var body: some View {
        let t = browser.current, page = !t.atHome && t.problem == nil
        VStack(spacing: 0) {
            if page {
                Toggle(isOn: Binding { browser.blocks(t.url) } set: { browser.setBlocks($0, t); Feel.step() }) {
                    Text(t.host).inter(20, 590).lineLimit(1)
                    Text(!browser.prefs.shield ? "Blocking is off in Settings" : !browser.blocks(t.url) ? "Nothing is blocked here" : t.blocked == 0 ? "Blocks ads and trackers" : t.blocked == 1 ? "1 ad or tracker blocked" : "\(t.blocked) ads and trackers blocked").inter(15, 400, Look.dim).contentTransition(.numericText())
                }.tint(Look.accent).disabled(!browser.prefs.shield).padding(.bottom, 26)
                HStack {
                    act("share", "Share") { if let u = t.url { later { browser.sharing = Shared(url: u) } } }
                    act(t.url.map(browser.prefs.isFavorite) == true ? "starred" : "star", "Favorite") { if let u = t.url { let on = browser.prefs.isFavorite(u); browser.prefs.toggle(u, Address.name(t.host)); browser.panel = nil; browser.tell(on ? "Removed from favorites" : "Added to favorites") } }
                    act("search", "Find") { later { t.web?.findInteraction?.presentFindNavigator(showingReplace: false) } }
                    if t.canForward { act("forward", "Forward") { browser.panel = nil; t.forward() } }
                }.padding(.bottom, 18)
            } else if t.canForward { row("forward", "Forward") { browser.panel = nil; withAnimation(Motion.move) { t.forward() } } }
            row("plus", "New tab") { browser.panel = nil; browser.newTab() }
            row("lock", "New private tab") { browser.panel = nil; browser.newTab(private: true) }
            row("clock", "History") { later { browser.panel = .history } }
            row("download", "Downloads") { later { browser.panel = .downloads } }
            row("gear", "Settings") { later { browser.panel = .settings } }
        }
        .padding(.horizontal, 28).padding(.top, 32).padding(.bottom, 6).frame(maxWidth: Look.column)
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { high = $0 }
        .frame(maxHeight: .infinity, alignment: .top)
        .presentationDetents([.height(high)]).presentationDragIndicator(.hidden)
    }
    /// One panel goes before the next one comes.
    private func later(_ f: @escaping () -> Void) { browser.panel = nil; Task { try? await Task.sleep(for: .milliseconds(380)); f() } }
    private func act(_ icon: String, _ name: String, _ f: @escaping () -> Void) -> some View {
        Button { Feel.touch(0.4); f() } label: { VStack(spacing: 9) { Icon(icon, 26).foregroundStyle(Look.text); Text(name).inter(13, 400, Look.mid) }.frame(maxWidth: .infinity, minHeight: 60) }.buttonStyle(Quiet())
    }
    private func row(_ icon: String, _ name: String, _ f: @escaping () -> Void) -> some View {
        Button { Feel.touch(0.4); f() } label: { HStack(spacing: 16) { Icon(icon).foregroundStyle(Look.dim); Text(name).inter(17); Spacer() }.frame(minHeight: 50) }.buttonStyle(Quiet())
    }
}

/// A panel's name in the middle, and the way out.
struct Head: View {
    let title: String
    @Environment(\.dismiss) private var dismiss
    init(_ t: String) { title = t }
    var body: some View {
        Text(title).inter(28, 590).frame(maxWidth: .infinity).padding(.top, 34).padding(.bottom, 14)
            .overlay(alignment: .topTrailing) { Button { dismiss() } label: { Icon("x").foregroundStyle(Look.dim).frame(width: 60, height: 60).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Close").padding(.top, 22) }
    }
}

struct HistoryPanel: View {
    let browser: Browser
    @State private var q = ""
    @State private var sure = false
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        let days = browser.history.days(matching: q)
        VStack(spacing: 0) {
            Head("History")
            if browser.history.visits.isEmpty { Empty("Nothing here yet", "Pages you visit are listed here.\nPages from private tabs are not.") } else {
                TextField("", text: $q, prompt: Text("Search history").foregroundStyle(Look.dim)).textInputAutocapitalization(.never).autocorrectionDisabled().submitLabel(.search).box().padding(.horizontal, 26).padding(.bottom, 4)
                List {
                    ForEach(days, id: \.day) { d in
                        Section {
                            ForEach(d.visits) { v in
                                Button { dismiss(); Task { try? await Task.sleep(for: .milliseconds(300)); browser.go(v.url) } } label: {
                                    HStack(spacing: 14) {
                                        VStack(alignment: .leading, spacing: 1) { Text(Address.words(v.url) ?? (v.title.isEmpty ? Address.host(v.url) : v.title)).inter(17).lineLimit(1); Text(Address.host(v.url)).inter(15, 400, Look.dim).lineLimit(1) }
                                        Spacer(minLength: 0)
                                        Text(v.last.formatted(date: .omitted, time: .shortened)).inter(15, 400, Look.dim).monospacedDigit()
                                    }.frame(minHeight: 52).contentShape(.rect)
                                }.buttonStyle(Quiet()).swipeActions { Button("Remove", role: .destructive) { withAnimation { browser.history.remove(v) } } }
                            }
                        } header: { Text(name(d.day)).inter(20, 590).textCase(nil).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 14).padding(.bottom, 2).background(Look.card) }
                        .listRowSeparator(.hidden).listSectionSeparator(.hidden).listRowBackground(Color.clear).listRowInsets(EdgeInsets(top: 0, leading: 26, bottom: 0, trailing: 26))
                    }
                    if days.isEmpty { Text("Nothing found").inter(17, 400, Look.dim).frame(maxWidth: .infinity).padding(.top, 60).listRowSeparator(.hidden).listRowBackground(Color.clear) }
                }
                .listStyle(.plain).scrollContentBackground(.hidden).scrollDismissesKeyboard(.immediately)
                Button("Delete history") { sure = true }.buttonStyle(Quiet()).inter(17, 400, Look.dim).frame(height: 54)
                    .confirmationDialog("Delete all history?", isPresented: $sure, titleVisibility: .visible) { Button("Delete history", role: .destructive) { withAnimation(Motion.move) { browser.history.remove(since: .distantPast) } } } message: { Text("This can’t be undone.") }
            }
        }.presentationDetents([.large])
    }
    private func name(_ d: Date) -> String { Calendar.current.isDateInToday(d) ? "Today" : Calendar.current.isDateInYesterday(d) ? "Yesterday" : d.formatted(.dateTime.weekday(.wide).day().month(.wide)) }
}

struct Empty: View {
    let title: String, text: String
    init(_ a: String, _ b: String) { title = a; text = b }
    var body: some View { VStack(spacing: 8) { Text(title).inter(20, 590); Text(text).inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5) }.padding(28).frame(maxWidth: .infinity, maxHeight: .infinity).padding(.bottom, 80) }
}

struct DownloadsPanel: View {
    @State private var show: URL?
    private let d = Downloads.shared
    var body: some View {
        VStack(spacing: 0) {
            Head("Downloads")
            if d.items.isEmpty { Empty("No downloads yet", "Files you save are listed here.\nYou also find them in the Files app.") } else {
                List {
                    ForEach(d.items) { i in
                        Button { if i.state == .done { show = i.file } } label: {
                            HStack(spacing: 16) {
                                Icon("file").foregroundStyle(Look.dim)
                                VStack(alignment: .leading, spacing: 1) { Text(i.name).inter(17).lineLimit(1).truncationMode(.middle); Text(state(i)).inter(15, 400, i.state == .failed ? Look.red : Look.dim).contentTransition(.numericText()) }
                                Spacer(minLength: 0)
                            }.frame(minHeight: 56).contentShape(.rect)
                        }.buttonStyle(Quiet())
                        .contextMenu { if i.state == .done { ShareLink("Share", item: i.file) }; Button("Delete", role: .destructive) { withAnimation { d.remove(i) } } }
                        .swipeActions { Button(i.state == .running ? "Stop" : "Delete", role: .destructive) { withAnimation { d.remove(i) } } }
                    }.listRowSeparator(.hidden).listRowBackground(Color.clear).listRowInsets(EdgeInsets(top: 0, leading: 26, bottom: 0, trailing: 26))
                }.listStyle(.plain).scrollContentBackground(.hidden)
            }
        }.presentationDetents([.large]).onAppear { d.look() }.quickLookPreview($show)
    }
    private func state(_ i: Downloads.Item) -> String { switch i.state { case .running: "\(Int(i.part * 100)) percent"; case .failed: "Did not finish"; case .done: "\(i.size.formatted(.byteCount(style: .file))), \(i.date.formatted(date: .abbreviated, time: .omitted))" } }
}

struct SettingsPanel: View {
    @Bindable var browser: Browser
    @State private var sure = false
    @State private var thanks = false
    @State private var policy = false
    var body: some View {
        @Bindable var p = browser.prefs
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Settings").padding(.horizontal, -26)
                part("Browser")
                HStack { Text("Search engine").inter(17); Spacer(); Menu { Picker("Search engine", selection: $p.engine) { ForEach(Engine.all) { Text($0.name).tag($0.name) } } } label: { HStack(spacing: 7) { Text(p.engine).inter(17, 400, Look.mid); Icon("down", 16).foregroundStyle(Look.dim) }.frame(minHeight: 52).contentShape(.rect) } }.frame(minHeight: 52)
                part("Privacy")
                Toggle(isOn: $p.shield) { Text("Block ads and trackers").inter(17); Text(p.week == 0 ? "Works on every site." : "\(p.week.formatted()) blocked in the last 7 days.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68)
                if Lock.possible { LockSwitch(browser: browser, title: "Lock private tabs with \(Lock.name)").frame(minHeight: 68) }
                Toggle(isOn: $p.brief) { Text("Close private tabs when you leave").inter(17); Text("They close as soon as you leave Aphelion.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68)
                Button { sure = true } label: { Text("Delete browsing data").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                    .confirmationDialog("Delete browsing data?", isPresented: $sure, titleVisibility: .visible) {
                        Button("From the last hour", role: .destructive) { wipe(.now.addingTimeInterval(-3600)) }
                        Button("Everything", role: .destructive) { wipe(.distantPast) }
                    } message: { Text("History, logins and what sites have saved.\nYou will be signed out of sites.") }
                part("Home screen")
                Toggle(isOn: $p.greeting) { Text("Greeting").inter(17) }.tint(Look.accent).frame(minHeight: 52)
                part("About")
                HStack { Text("Version").inter(17); Spacer(); Text("\(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")").inter(17, 400, Look.mid) }.frame(minHeight: 52)
                Button { policy = true } label: { Text("Privacy policy").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                Button { thanks = true } label: { Text("Licenses").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                Text("Aphelion has no account and no server.\nIt sends nothing about you to anyone.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(4).frame(maxWidth: .infinity).padding(.top, 34).padding(.bottom, 30)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden).presentationDetents([.large]).sheet(isPresented: $thanks) { Licenses().presentationBackground(Look.card).preferredColorScheme(.dark) }
        .sheet(isPresented: $policy) { Policy().presentationBackground(Look.card).preferredColorScheme(.dark) }
        .sensoryFeedback(.selection, trigger: [p.shield, p.lock, p.greeting, p.brief])
    }
    private func part(_ t: String) -> some View { Text(t).inter(20, 590).padding(.top, 34).padding(.bottom, 4) }
    private func wipe(_ d: Date) { browser.panel = nil; Task { await browser.forget(since: d) } }
}

struct Policy: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Privacy policy").padding(.horizontal, -26)
                one("Nothing is collected", "Aphelion has no account, no server and no statistics. The people who make it receive nothing about you or what you do.")
                one("What stays on your iPhone", "History, tabs, favorites, downloads and settings are kept on this iPhone. Your iPhone’s backup may include them. Private tabs save nothing. In Settings you can delete history and what sites have saved. You remove favorites and downloads one by one.")
                one("What goes out", "The sites you open, and the companies they work with, see your request the way they do in any browser. When you search, your words go to the search engine you chose. In normal tabs, Apple’s web engine can check addresses against a list of dangerous sites. That is off in private tabs.")
                one("Camera, microphone and location", "A site can only use them if you allow it. Aphelion itself doesn’t use them.")
                one("Face ID", "It locks private tabs if you turn that on. Your iPhone does the check and only answers yes or no.")
                Text("The same text is on the web, where questions can be asked too.").inter(15, 400, Look.dim).padding(.top, 14)
                Link(destination: URL(string: "https://github.com/blanco16management-svg/aphelion/blob/main/PRIVACY.md")!) { Text("Open on the web").inter(17, 510).frame(minHeight: 52, alignment: .leading) }.buttonStyle(Quiet()).padding(.bottom, 40)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden)
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 4) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).lineSpacing(4) }.padding(.vertical, 14) }
}

struct Licenses: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Licenses").padding(.horizontal, -26)
                one("Aphelion", "Free and open source, under the GPL-3.0.")
                one("EasyList and EasyPrivacy", "The block lists, by the EasyList authors at easylist.to. Used under CC BY-SA 3.0, turned into rules that Apple’s web engine reads.")
                one("Inter", "The typeface, by the Inter Project Authors. Used under the SIL Open Font License 1.1.")
                Text(Bundle.main.url(forResource: "OFL", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "").inter(13, 400, Look.dim).padding(.top, 10).padding(.bottom, 40)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden)
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 2) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).lineSpacing(4) }.padding(.vertical, 14) }
}
