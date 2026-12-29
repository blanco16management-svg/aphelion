import SwiftUI
import QuickLook

/// Everything for this page, and the rest of Aphelion below it.
struct MenuPanel: View {
    let browser: Browser, stage: Stage
    var body: some View {
        let t = browser.current, page = !t.atHome && t.problem == nil
        let look = Self.two(browser, stage.size) ? AnyLayout(HStackLayout(alignment: .top, spacing: 44)) : AnyLayout(VStackLayout(spacing: 0))
        look {
            VStack(spacing: 0) {
                if page { site(t) } else if t.canForward { row("forward", "Forward") { browser.panel = nil; withAnimation(Motion.move) { t.forward() } } }
            }
            VStack(spacing: 0) {
                row("plus", "New tab") { browser.panel = nil; browser.newTab() }
                row("lock", "New private tab") { browser.panel = nil; browser.newTab(private: true) }
                row("clock", "History") { browser.panel = .history }
                row("download", "Downloads") { browser.panel = .downloads }
                row("speed", "Speed test") { later { browser.speed() } }
                row("gear", "Settings") { browser.panel = .settings }
            }
        }
        .padding(.horizontal, 28).padding(.top, 30).padding(.bottom, 22)
    }
    /// The phone lies on its side: this page to the left, and the rest beside it.
    static func two(_ b: Browser, _ s: CGSize) -> Bool { !b.current.atHome && b.current.problem == nil && s.width > s.height * 1.15 }
    /// What you can do with the page you are on.
    @ViewBuilder private func site(_ t: Tab) -> some View {
        Toggle(isOn: Binding { browser.blocks(t.url) } set: { browser.setBlocks($0, t); Feel.step() }) {
            Text(t.host).inter(20, 590).lineLimit(1)
            Text(!browser.prefs.shield ? "Blocking is off in Settings" : !browser.blocks(t.url) ? "Nothing is blocked here" : t.blocked == 0 ? "Blocks ads and trackers" : t.blocked == 1 ? "1 ad or tracker blocked" : "\(t.blocked) ads and trackers blocked").inter(15, 400, Look.dim).contentTransition(.numericText())
        }.tint(Look.accent).disabled(!browser.prefs.shield).padding(.bottom, 26)
        HStack {
            act("share", "Share") { if let u = t.url { later { browser.sharing = Shared(url: u, quiet: t.isPrivate) } } }
            act(t.url.map(browser.prefs.isFavorite) == true ? "starred" : "star", "Favorite") { if let u = t.url { let on = browser.prefs.isFavorite(u); browser.prefs.toggle(u, Address.name(t.host)); browser.panel = nil; browser.tell(on ? "Removed from favorites" : "Added to favorites", on ? "star" : "starred") } }
            act("search", "Find") { later { t.web?.findInteraction?.presentFindNavigator(showingReplace: false) } }
            if t.canForward { act("forward", "Forward") { browser.panel = nil; t.forward() } }
        }.padding(.bottom, 18)
        if !t.tor {
            Toggle(isOn: Binding { browser.desktop(t.url, t) } set: { on in Feel.step(); later { browser.setDesktop(on, t) } }) { HStack(spacing: 16) { Icon("desktop").foregroundStyle(Look.dim); Text("Desktop site").inter(17) } }.tint(Look.accent).frame(minHeight: 50)
        }
        TextSize(browser: browser, tab: t)
        #if HANDLES
        if let n = Handles.whose(t.url) { NameRows(browser: browser, name: n) { i, w, f in AnyView(row(i, w, f)) } }
        #endif
    }
    /// Not a panel: this one goes first.
    private func later(_ f: @escaping () -> Void) { browser.panel = nil; Task { try? await Task.sleep(for: .milliseconds(380)); f() } }
    private func act(_ icon: String, _ name: String, _ f: @escaping () -> Void) -> some View {
        Button { guard !stage.pulling else { return }; Feel.touch(0.4); f() } label: { VStack(spacing: 9) { Icon(icon, 26).foregroundStyle(Look.text); Text(name).inter(13, 400, Look.mid) }.frame(maxWidth: .infinity, minHeight: 60) }.buttonStyle(Quiet())
    }
    private func row(_ icon: String, _ name: String, _ f: @escaping () -> Void) -> some View {
        Button { guard !stage.pulling else { return }; Feel.touch(0.4); f() } label: { HStack(spacing: 16) { Icon(icon).foregroundStyle(Look.dim); Text(name).inter(17); Spacer() }.frame(minHeight: 50) }.buttonStyle(Quiet())
    }
}

/// Smaller and larger text on this site. The page behind the menu shows it right away.
private struct TextSize: View {
    let browser: Browser, tab: Tab
    var body: some View {
        let n = browser.size(tab.url, tab), all = Browser.steps, i = all.firstIndex { $0 >= n } ?? 2
        HStack(spacing: 0) {
            HStack(spacing: 16) { Icon("size").foregroundStyle(Look.dim); Text("Text size").inter(17).lineLimit(1) }.accessibilityHidden(true)
            Spacer(minLength: 8)
            step("minus", "Smaller text", i > 0) { all[i - 1] }
            Button { set(100) } label: { Text("\(n)%").inter(17, 400, n == 100 ? Look.dim : Look.text).monospacedDigit().contentTransition(.numericText(value: Double(n))).frame(width: 56, height: 50).contentShape(.rect) }.buttonStyle(Quiet()).disabled(n == 100).accessibilityLabel("Text size, \(n) percent").accessibilityHint("Back to 100 percent")
            step("plus", "Larger text", i < all.count - 1) { all[i + 1] }
        }.frame(minHeight: 50).padding(.trailing, -11).dynamicTypeSize(...DynamicTypeSize.accessibility2)
    }
    private func step(_ icon: String, _ name: String, _ on: Bool, _ to: @escaping () -> Int) -> some View {
        Button { set(to()) } label: { Icon(icon, 20).foregroundStyle(on ? Look.text : Look.dim).opacity(on ? 1 : 0.4).frame(width: 44, height: 50).contentShape(.rect) }.buttonStyle(Quiet()).disabled(!on).accessibilityLabel(name)
    }
    private func set(_ n: Int) { Feel.step(); withAnimation(Motion.quick) { browser.setSize(n, tab) } }
}

/// A panel's name in the middle, and the way out.
struct Head: View {
    let title: String
    @Environment(\.dismiss) private var dismiss
    @Environment(\.shut) private var shut
    init(_ t: String) { title = t }
    var body: some View {
        Text(title).inter(28, 590).frame(maxWidth: .infinity).padding(.top, 34).padding(.bottom, 14)
            .overlay(alignment: .topTrailing) { Button { if let shut { shut() } else { dismiss() } } label: { Icon("x").foregroundStyle(Look.dim).frame(width: 60, height: 60).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityLabel("Close").padding(.top, 22) }
    }
}

struct HistoryPanel: View {
    let browser: Browser
    @State private var q = ""
    @State private var sure = false
    @Environment(\.shut) private var shut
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
                                Button { shut?(); Task { try? await Task.sleep(for: .milliseconds(240)); browser.go(v.url) } } label: {
                                    HStack(spacing: 14) {
                                        VStack(alignment: .leading, spacing: 1) { Text(Address.words(v.url) ?? (v.title.isEmpty ? Address.host(v.url) : v.title)).inter(17).lineLimit(1); Text(Address.host(v.url)).inter(15, 400, Look.dim).lineLimit(1) }
                                        Spacer(minLength: 0)
                                        Text(v.last.formatted(date: .omitted, time: .shortened)).inter(15, 400, Look.dim).monospacedDigit()
                                    }.frame(minHeight: 52).contentShape(.rect)
                                }.buttonStyle(Quiet()).swipeActions { Button("Remove", role: .destructive) { withAnimation { browser.history.remove(v) } } }
                            }
                        } header: { Text(name(d.day)).inter(20, 590).textCase(nil).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 14).padding(.bottom, 2) }
                        .listRowSeparator(.hidden).listSectionSeparator(.hidden).listRowBackground(Color.clear).listRowInsets(EdgeInsets(top: 0, leading: 26, bottom: 0, trailing: 26))
                    }
                    if days.isEmpty { Text("Nothing found").inter(17, 400, Look.dim).frame(maxWidth: .infinity).padding(.top, 60).listRowSeparator(.hidden).listRowBackground(Color.clear) }
                }
                .listStyle(.plain).scrollContentBackground(.hidden).scrollDismissesKeyboard(.immediately).modifier(Pulls())
                Button("Delete history") { sure = true }.buttonStyle(Quiet(54)).inter(17, 400, Look.dim)
                    .confirmationDialog("Delete all history?", isPresented: $sure, titleVisibility: .visible) { Button("Delete history", role: .destructive) { withAnimation(Motion.move) { browser.forgetHistory() } } } message: { Text("This can’t be undone.") }
            }
        }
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
                        Button { if i.state == .done { show = i.file } else if d.canTry(i) { Feel.touch(0.4); withAnimation(Motion.quick) { d.again(i) } } } label: {
                            HStack(spacing: 16) {
                                Icon("file").foregroundStyle(Look.dim)
                                VStack(alignment: .leading, spacing: 1) { Text(i.name).inter(17).lineLimit(1).truncationMode(.middle); Text(state(i)).inter(15, 400, i.state == .failed ? Look.red : Look.dim).contentTransition(.numericText()) }
                                Spacer(minLength: 0)
                                if d.canTry(i) { Text("Try again").inter(15, 510, Look.mid) }
                            }.frame(minHeight: 56).contentShape(.rect)
                        }.buttonStyle(Quiet())
                        .contextMenu { if d.canTry(i) { Button("Try again") { d.again(i) } }; if i.state == .done { ShareLink("Share", item: i.file) }; Button("Delete", role: .destructive) { withAnimation { d.remove(i) } } }
                        .swipeActions { Button(i.state == .running ? "Stop" : "Delete", role: .destructive) { withAnimation { d.remove(i) } } }
                    }.listRowSeparator(.hidden).listRowBackground(Color.clear).listRowInsets(EdgeInsets(top: 0, leading: 26, bottom: 0, trailing: 26))
                }.listStyle(.plain).scrollContentBackground(.hidden).modifier(Pulls())
            }
        }.onAppear { d.look() }.quickLookPreview($show)
    }
    private func state(_ i: Downloads.Item) -> String { switch i.state { case .running: "\(Int(i.part * 100)) percent"; case .failed: "Did not finish"; case .done: "\(i.size.formatted(.byteCount(style: .file))), \(i.date.formatted(date: .abbreviated, time: .omitted))" } }
}

struct SettingsPanel: View {
    @Bindable var browser: Browser
    @State private var sure = false
    @State private var thanks = false
    @State private var counting = false
    @State private var policy = false
    /// A shorter time that would delete something right away, until you say yes.
    @State private var shorter: Int?
    var body: some View {
        @Bindable var p = browser.prefs
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Settings").padding(.horizontal, -26)
                part("Browser")
                HStack { Text("Search engine").inter(17); Spacer(); Menu { Picker("Search engine", selection: $p.engine) { ForEach(Engine.all) { Text($0.name).tag($0.name) } } } label: { HStack(spacing: 7) { Text(p.engine).inter(17, 400, Look.mid); Icon("down", 16).foregroundStyle(Look.dim) }.frame(minHeight: 52).contentShape(.rect) }.accessibilityLabel("Search engine").accessibilityValue(p.engine) }.frame(minHeight: 52)
                #if HANDLES
                Button { browser.panel = .handle } label: { HStack { Text("@handle").inter(17); Spacer(); Text(Handles.shared.me.map { "@\($0.name)" } ?? (Handles.shared.removed == nil ? "None" : "Removed")).inter(17, 400, Look.mid).lineLimit(1) }.frame(minHeight: 52).contentShape(.rect) }.buttonStyle(Quiet())
                #endif
                part("Privacy")
                Toggle(isOn: $p.shield) { Text("Block ads and trackers").inter(17); Text(p.week == 0 ? "Works on every site." : "\(p.week.formatted()) blocked in the last 7 days.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68)
                if p.shield {
                    HStack {
                        VStack(alignment: .leading, spacing: 1) { Text("How strict").inter(17); Text(p.strict ? "Also stops what the site itself puts in." : "Sites keep working as they should.").inter(15, 400, Look.dim) }
                        Spacer()
                        Menu { Picker("How strict", selection: $p.strict) { Text("Standard").tag(false); Text("Strict").tag(true) } } label: { HStack(spacing: 7) { Text(p.strict ? "Strict" : "Standard").inter(17, 400, Look.mid); Icon("down", 16).foregroundStyle(Look.dim) }.frame(minHeight: 52).contentShape(.rect) }.accessibilityLabel("How strict").accessibilityValue(p.strict ? "Strict" : "Standard")
                    }.frame(minHeight: 68)
                }
                if p.shield {
                    Toggle(isOn: $p.lists) { Text("Update the block lists").inter(17); Text("New ones come from Aphelion’s website.\nYours are from \(Self.day(Blocker.shared.version)).").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 84)
                }
                Button { browser.panel = .report } label: { HStack { Text("Privacy report").inter(17); Spacer(); Text(p.week.formatted()).inter(17, 400, Look.mid).monospacedDigit() }.frame(minHeight: 52).contentShape(.rect) }.buttonStyle(Quiet())
                if Lock.possible { LockSwitch(browser: browser, title: "Lock private tabs with \(Lock.name)").frame(minHeight: 68) }
                Toggle(isOn: $p.brief) { Text("Close private tabs when you leave").inter(17); Text("They close as soon as you leave Aphelion.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68)
                HStack {
                    VStack(alignment: .leading, spacing: 1) { Text("Delete history after").inter(17); Text("Older history goes by itself.\nYou stay signed in.").inter(15, 400, Look.dim) }
                    Spacer()
                    Menu { Picker("Delete history after", selection: Binding { p.keep } set: { keep($0) }) { ForEach([0, 1, 7, 30], id: \.self) { Text(Self.time($0)).tag($0) } } } label: { HStack(spacing: 7) { Text(Self.time(p.keep)).inter(17, 400, Look.mid); Icon("down", 16).foregroundStyle(Look.dim) }.frame(minHeight: 52).contentShape(.rect) }.accessibilityLabel("Delete history after").accessibilityValue(Self.time(p.keep))
                }.frame(minHeight: 84)
                    .confirmationDialog("Delete older history now?", isPresented: Binding { shorter != nil } set: { if !$0 { shorter = nil } }, titleVisibility: .visible, presenting: shorter) { n in
                        Button("Delete older history", role: .destructive) { p.keep = n; browser.tidy() }
                    } message: { n in Text("Everything older than \(Self.time(n).lowercased()) is deleted. This can’t be undone.") }
                Button { sure = true } label: { Text("Delete browsing data").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                    .confirmationDialog("Delete browsing data?", isPresented: $sure, titleVisibility: .visible) {
                        Button("From the last hour", role: .destructive) { wipe(.now.addingTimeInterval(-3600)) }
                        Button("Everything", role: .destructive) { wipe(.distantPast) }
                    } message: { Text("History, logins and what sites have saved.\nYou will be signed out of sites.") }
                #if BROWSER
                part("iPhone")
                Button { URL(string: UIApplication.openDefaultApplicationsSettingsURLString).map { UIApplication.shared.open($0) } } label: { Text("Make Aphelion your browser").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                #endif
                part("Look")
                Button { browser.panel = .look } label: { HStack { Text("Galaxy and app icon").inter(17); Spacer(); Text("\(p.tone.name), \(Wardrobe.shared.worn.name)").inter(17, 400, Look.mid) }.frame(minHeight: 52).contentShape(.rect) }.buttonStyle(Quiet())
                part("Home screen")
                Toggle(isOn: $p.greeting) { Text("Greeting").inter(17) }.tint(Look.accent).frame(minHeight: 52)
                Toggle(isOn: $p.numbers) { Text("Your numbers").inter(17); Text("How many ads and trackers were stopped.").inter(15, 400, Look.dim) }.tint(Look.accent).frame(minHeight: 68)
                Button { counting = true } label: { HStack { Text("Countdown").inter(17); Spacer(); Text(p.countdown.map { $0.name.isEmpty ? "On" : $0.name } ?? "Off").inter(17, 400, Look.mid).lineLimit(1) }.frame(minHeight: 52).contentShape(.rect) }.buttonStyle(Quiet())
                part("About")
                HStack { Text("Version").inter(17); Spacer(); Text("\(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")").inter(17, 400, Look.mid) }.frame(minHeight: 52)
                Button { policy = true } label: { Text("Privacy policy").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                Button { thanks = true } label: { Text("Licenses").inter(17).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet())
                Text("You need no account, and there are no statistics.\nWhat you do in Aphelion stays on your iPhone.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(4).frame(maxWidth: .infinity).padding(.top, 34).padding(.bottom, 30)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden).modifier(Pulls()).sheet(isPresented: $thanks) { Licenses().environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark) }
        .sheet(isPresented: $counting) { CountdownPanel(browser: browser).environment(\.shut, nil) }
        .sheet(isPresented: $policy) { Policy().environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark) }
        .sensoryFeedback(.selection, trigger: [p.shield, p.lock, p.greeting, p.brief, p.numbers, p.lists])
    }
    private static func day(_ v: String) -> String { (try? Date(String(v.prefix(10)), strategy: .iso8601.year().month().day()))?.formatted(.dateTime.day().month(.wide)) ?? v }
    private func part(_ t: String) -> some View { Text(t).inter(20, 590).padding(.top, 34).padding(.bottom, 4) }
    static func time(_ days: Int) -> String { switch days { case 1: "A day"; case 7: "A week"; case 30: "A month"; default: "Never" } }
    private func keep(_ n: Int) { let edge = Date.now.addingTimeInterval(Double(-n) * 86400); if n > 0, browser.history.visits.contains(where: { $0.last < edge }) { shorter = n } else { browser.prefs.keep = n } }
    private func wipe(_ d: Date) { browser.panel = nil; Task { await browser.forget(since: d) } }
}

struct Policy: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Privacy policy").padding(.horizontal, -26)
                one("What you do is not collected", "You need no account, and there are no statistics. The people who make Aphelion don’t see what you do in it.")
                one("Who is responsible", "[the maker's name] in Sweden. Write to hello@aphelionbrowser.com about anything here.")
                #if HANDLES
                one("@handle", "You never have to have one. If you choose one, Aphelion’s server keeps the name, your number and the month you joined, and scrambled versions of your recovery code and of a key for each device. Anyone can see your name and number on your page. The server isn’t told which iPhone you have or when you use Aphelion. It runs at Cloudflare, a company in the USA. You have to be 16 or older.")
                one("Deleting it", "Settings, @handle, Delete. It is gone from the server at once, and from its safety copies after 30 days at most. The key and the code are in this iPhone’s keychain and can stay there if you delete the app. Remove or delete your @handle first if you don’t want that.")
                one("Reports and blocked names", "When you report a name, the server keeps the name, what you wrote and your mail address if you gave one, until it is answered. The names you block are only on this iPhone.")
                #endif
                one("What stays on your iPhone", "History, tabs, favorites, downloads, settings and how much was blocked are kept on this iPhone. Your iPhone’s backup may include them. Private tabs save nothing. In Settings you can delete history and what sites have saved. You remove favorites and downloads one by one.")
                one("What goes out", "The sites you open, and the companies they work with, see your request the way they do in any browser. When you search, your words go to the search engine you chose. In normal tabs, Apple’s web engine can check addresses against a list of dangerous sites. That is off in private tabs.")
                one("Icons of your favorites", "Each one comes from the site itself, without cookies, and is then kept on this iPhone. The site sees your IP address, like when you open it.")
                one("Block lists", "New ones come from Aphelion’s own website, once a day at most. It sees your IP address, like any site does, and isn’t told anything else. You can turn this off in Settings.")
                one("Privacy report", "Aphelion counts how many ads and trackers were stopped each day, on this iPhone only. It doesn’t save which sites they were on. If you turn on the Sunday notification, your iPhone makes it by itself.")
                one("When a page doesn’t load", "Aphelion then checks if your internet works. It asks a page at Apple and an address at Cloudflare, and doesn’t tell them which site you wanted. In tabs that use Tor it doesn’t ask.")
                one("Tor", "If you turn it on, private tabs go through the Tor network. Sites then see the address of a Tor server instead of yours. Your internet provider can see that you use Tor, but not where you go.")
                one("Speed test", "It gets and sends test files at Cloudflare, only when you start it. They see your IP address. The results are kept on this iPhone.")
                one("Camera, microphone and location", "A site can only use them if you allow it. Aphelion itself doesn’t use them.")
                one("Face ID", "It locks private tabs if you turn that on. Your iPhone does the check and only answers yes or no.")
                Text("On the web it says more, also about your rights and how to complain.").inter(15, 400, Look.dim).padding(.top, 14)
                Link(destination: URL(string: "https://aphelionbrowser.com/privacy")!) { Text("Open on the web").inter(17, 510).frame(minHeight: 52, alignment: .leading) }.buttonStyle(Quiet()).padding(.bottom, 40)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden)
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 4) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).lineSpacing(4) }.padding(.vertical, 14) }
}

/// The notices and licenses of everything inside Tor, made by tools/licenses.py. Long, so it is read in pieces.
private struct Libraries: View {
    @State private var parts: [String] = []
    var body: some View {
        ScrollView { LazyVStack(alignment: .leading, spacing: 14) { Head("Libraries").padding(.horizontal, -26); ForEach(Array(parts.enumerated()), id: \.offset) { Text($1).inter(13, 400, Look.dim).frame(maxWidth: .infinity, alignment: .leading) } }.padding(.horizontal, 26).padding(.bottom, 40) }
            .task { parts = await Self.read() }
    }
    @concurrent private static func read() async -> [String] { (Bundle.main.url(forResource: "libraries", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "").components(separatedBy: "\n\n").filter { !$0.isEmpty } }
}

struct Licenses: View {
    @State private var libraries = false
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Licenses").padding(.horizontal, -26)
                one("Aphelion", "Under the GPL-3.0. The code is at aphelionbrowser.com/get/source.")
                one("EasyList and EasyPrivacy", "The block lists, by the EasyList authors at easylist.to. Changed into rules that Apple’s web engine reads. They and the changed ones, at aphelionbrowser.com/lists, are under CC BY-SA 3.0: creativecommons.org/licenses/by-sa/3.0.")
                one("Tor", "Private tabs can use Tor through Arti, made by the Tor Project. Aphelion is not made or approved by the Tor Project. Tor is their trademark.")
                Button("Arti and the libraries it needs") { libraries = true }.buttonStyle(Quiet(52)).inter(17, 510)
                one("Inter", "The typeface, by the Inter Project Authors. Used under the SIL Open Font License 1.1.")
                Text(Bundle.main.url(forResource: "OFL", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "").inter(13, 400, Look.dim).padding(.top, 10).padding(.bottom, 40)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden).sheet(isPresented: $libraries) { Libraries().environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark) }
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 2) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).lineSpacing(4) }.padding(.vertical, 14) }
}
