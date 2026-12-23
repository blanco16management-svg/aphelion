import SwiftUI
import WebKit

struct Shared: Identifiable { let url: URL; var id: URL { url } }
/// Tabs that belong together, under a name you chose.
nonisolated struct TabGroup: Codable, Sendable, Identifiable, Equatable { let id: UUID; var name: String; init(id: UUID = UUID(), name: String) { self.id = id; self.name = name } }
enum Panel: String, Identifiable { case menu, history, downloads, settings; var id: String { rawValue } }

/// All tabs, and what is on the screen.
@Observable final class Browser {
    private(set) var tabs: [Tab] = []
    private(set) var privates: [Tab] = []
    private(set) var current: Tab
    private(set) var groups: [TabGroup] = []
    /// The group you are in, or nil for all tabs.
    private(set) var group: UUID?
    let prefs: Prefs, history: History, lock = Lock()
    var panel: Panel?
    var sharing: Shared?
    var typing = false
    /// A link that wants to open another app.
    var leaving: URL?
    /// A short line above the bar, like "Opened in a new tab".
    private(set) var note: String?
    private(set) var closed: [(url: URL, title: String)] = []
    @ObservationIgnored private let file: URL?
    @ObservationIgnored private var saving: Task<Void, Never>?
    @ObservationIgnored private var noting: Task<Void, Never>?

    private nonisolated struct Saved: Codable, Sendable { struct One: Codable, Sendable { let id: UUID, url: URL?, title: String, group: UUID? }; let tabs: [One], current: UUID, groups: [TabGroup]?, group: UUID? }

    init(prefs: Prefs = Prefs(), history: History = History(), file: URL? = Files.home.appending(path: "tabs.json")) {
        self.prefs = prefs; self.history = history; self.file = file
        let s: Saved? = file.flatMap(Files.read)
        let kept: [TabGroup] = s?.groups ?? [], known = Set(kept.map { $0.id })
        let all: [Tab] = (s?.tabs ?? []).map { o in let t = Tab(id: o.id, url: o.url, title: o.title); t.group = o.group.flatMap { known.contains($0) ? $0 : nil }; return t }
        let now = all.first { $0.id == s?.current } ?? all.last ?? Tab()
        tabs = all.isEmpty ? [now] : all; current = now; groups = kept
        if let g = s?.group, now.group == g { group = g }
        for t in tabs { t.browser = self }
        // The page you were on first, so its picture is there from the start. The others are read while you look at it.
        current.shot = Self.read(current.id)
        let rest = tabs.filter { $0 !== current && $0.url != nil }
        Task { for t in rest where t.shot == nil { if let i = await Self.ready(t.id), t.shot == nil { t.shot = i } } }
        Downloads.shared.started = { [weak self] in self?.tell("Downloading") }
        current.wake()
    }

    var isPrivate: Bool { current.isPrivate }
    /// The tabs you move between: the private ones, those in your group, or all.
    var list: [Tab] { isPrivate ? privates : inGroup(group) }
    func others(_ isPrivate: Bool) -> [Tab] { isPrivate ? privates : tabs }
    func inGroup(_ g: UUID?) -> [Tab] { g == nil ? tabs : tabs.filter { $0.group == g } }
    var place: Int { list.firstIndex { $0 === current } ?? 0 }

    // MARK: Private

    /// Lives only in memory, and only while there are private tabs.
    static var store: WKWebsiteDataStore?
    static var privateStore: WKWebsiteDataStore { if let store { return store }; let s = WKWebsiteDataStore.nonPersistent(); store = s; return s }
    private func forgetPrivate() { Self.store = nil; lock.close() }

    /// Private tabs are closed until you show that it's you.
    var sealed: Bool { prefs.lock && !lock.open }
    /// Closes them again. Nothing from a private tab stays on the screen or can be heard.
    func seal() {
        guard prefs.lock else { return }
        lock.close()
        for t in privates { t.web?.setAllMediaPlaybackSuspended(true) }
        guard isPrivate else { return }
        panel = nil; sharing = nil; leaving = nil; typing = false; note = nil
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        if let a = UIViewController.top as? UIAlertController { a.dismiss(animated: false) }
    }
    /// Runs now, or as soon as private tabs are open.
    func whenOpen(_ isPrivate: Bool, _ f: @escaping () -> Void) { if isPrivate, sealed { lock.then(f) } else { f() } }
    /// It's you: what was playing may play again.
    func opened() {
        guard !sealed else { return }
        for t in privates { t.web?.setAllMediaPlaybackSuspended(false) }
        if isPrivate { current.wake() }
    }

    // MARK: Tabs

    @discardableResult func newTab(private p: Bool = false, url: URL? = nil, behind: Bool = false) -> Tab {
        let t = Tab(isPrivate: p, url: nil, fromHome: url == nil); t.browser = self
        if !p { t.group = group }
        insert(t)
        if !behind { select(t) }
        if let url { t.atHome = false; t.url = url; whenOpen(p) { [weak t] in t?.go(url) } }
        if behind { tell("Opened in a new tab") }
        save()
        return t
    }
    /// A page asked for a new window.
    func open(from: Tab, with c: WKWebViewConfiguration) -> WKWebView {
        let t = Tab(isPrivate: from.isPrivate, url: nil, fromHome: false); t.browser = self; t.atHome = false; t.loading = true; t.group = from.group
        insert(t, after: from); let w = t.adopt(c)
        // First the mark on the link you tapped goes away, so it isn't in this tab's picture.
        Task { try? await Task.sleep(for: .milliseconds(180)); await from.picture(); if current === from { select(t, picture: false) } }
        return w
    }
    private func insert(_ t: Tab, after: Tab? = nil) {
        if t.isPrivate { privates.insert(t, at: after.flatMap { a in privates.firstIndex { $0 === a } }.map { $0 + 1 } ?? privates.count) } else { tabs.insert(t, at: after.flatMap { a in tabs.firstIndex { $0 === a } }.map { $0 + 1 } ?? tabs.count) }
    }
    func select(_ t: Tab, picture: Bool = true) {
        guard t !== current else { return }
        let old = current
        if picture, old.web != nil { Task { await old.picture() } }
        if old.isPrivate, !t.isPrivate { seal() }
        old.used = .now; current = t; t.used = .now; t.small = false
        if !t.isPrivate, let g = group, t.group != g { group = t.group }
        whenOpen(t.isPrivate) { [weak t] in t?.wake() }
        save(); Task { await rest() }
    }
    /// Only the newest few pages stay in memory, and those that play something.
    private func rest(keep: Int = 6) async {
        let awake = (tabs + privates).filter { $0.web != nil && $0 !== current }.sorted { $0.used < $1.used }
        guard awake.count > keep else { return }
        for t in awake.prefix(awake.count - keep) where await t.quiet() && t !== current { t.sleep() }
    }
    func close(_ t: Tab) {
        let l = t.isPrivate ? privates : list, i = l.firstIndex { $0 === t } ?? 0
        if !t.isPrivate, let u = t.url { closed.insert((u, t.name), at: 0); if closed.count > 12 { closed.removeLast() } }
        t.drop()
        if t.isPrivate { privates.removeAll { $0 === t }; if privates.isEmpty { forgetPrivate() } } else { tabs.removeAll { $0 === t }; try? FileManager.default.removeItem(at: Self.shot(t.id)) }
        if tabs.isEmpty { tabs = [fresh()] }
        if t === current {
            let left = t.isPrivate ? privates : inGroup(group)
            if left.isEmpty { if !t.isPrivate { group = nil }; current = newest } else { current = left[min(i, left.count - 1)] }
            current.used = .now; whenOpen(current.isPrivate) { [weak current] in current?.wake() }
        }
        save()
    }
    private func fresh() -> Tab { let n = Tab(); n.browser = self; n.group = group; return n }
    /// The normal tab you used last.
    private var newest: Tab { inGroup(group).max { $0.used < $1.used } ?? tabs.max { $0.used < $1.used } ?? tabs[0] }
    /// All private tabs, or all in the group you are in.
    func closeAll(private p: Bool) {
        let gone = p ? privates : list.filter { !$0.isPrivate }
        for t in gone { t.drop(); if !p { try? FileManager.default.removeItem(at: Self.shot(t.id)) } }
        if p { privates = []; forgetPrivate(); if current.isPrivate { current = newest; current.wake() } } else {
            let ids = Set(gone.map(\.id)); tabs.removeAll { ids.contains($0.id) }
            if tabs.isEmpty { tabs = [fresh()] }
            if !current.isPrivate, ids.contains(current.id) { group = nil; current = newest; current.wake() }
        }
        save()
    }
    func show(private p: Bool) {
        guard p != isPrivate else { return }
        if p { if let t = privates.max(by: { $0.used < $1.used }) { select(t) } else { newTab(private: true) } } else {
            select(newest)
            // An empty private tab is nothing to come back to.
            let empty = privates.filter { $0.atHome && $0.web == nil }
            if !empty.isEmpty { privates.removeAll { t in empty.contains { $0 === t } }; if privates.isEmpty { forgetPrivate() } }
        }
    }
    func reopen(_ i: Int = 0) { guard closed.indices.contains(i) else { return }; let c = closed.remove(at: i); newTab(url: c.url) }
    func relax() { Task { await rest(keep: 0) } }

    // MARK: Groups and order

    func enter(_ g: UUID?) {
        guard g != group else { return }
        group = g
        if let g, !isPrivate, current.group != g, let t = tabs.filter({ $0.group == g }).max(by: { $0.used < $1.used }) { select(t) }
        save()
    }
    @discardableResult func addGroup(_ name: String, with t: Tab? = nil) -> TabGroup {
        let n = name.trimmingCharacters(in: .whitespacesAndNewlines), g = TabGroup(name: String((n.isEmpty ? "Group" : n).prefix(40)))
        groups.append(g); if let t { move(t, to: g.id) }; save(); return g
    }
    func rename(_ g: UUID, _ name: String) { let n = name.trimmingCharacters(in: .whitespacesAndNewlines); if !n.isEmpty, let i = groups.firstIndex(where: { $0.id == g }) { groups[i].name = String(n.prefix(40)); save() } }
    /// The tabs stay, outside of any group.
    func removeGroup(_ g: UUID) { groups.removeAll { $0.id == g }; for t in tabs where t.group == g { t.group = nil }; if group == g { group = nil }; save() }
    func move(_ t: Tab, to g: UUID?) {
        guard !t.isPrivate, t.group != g else { return }
        t.group = g
        if t === current, group != nil { group = g }
        save()
    }
    /// After looking around among the groups: back to the one that the tab on the screen is in.
    func follow() { if !isPrivate, group != nil, current.group != group { group = current.group; save() } }
    /// Every tab whose name or address has all these words, from all groups. Nil when there is nothing to look for.
    func find(_ words: String) -> [Tab]? {
        let w = words.split(separator: " ").map(String.init); guard !w.isEmpty else { return nil }
        return others(isPrivate).filter { t in let s = "\(t.name) \(t.atHome ? "" : t.url?.absoluteString ?? "")"; return w.allSatisfy { s.localizedStandardContains($0) } }
    }
    func closeOthers(_ t: Tab) { select(t); for o in list where o !== t { close(o) } }
    /// Puts one tab where another one is.
    func move(_ id: UUID, onto other: UUID) {
        guard id != other else { return }
        func moved(_ l: [Tab]) -> [Tab]? {
            guard let a = l.firstIndex(where: { $0.id == id }), let b = l.firstIndex(where: { $0.id == other }) else { return nil }
            var l = l; let t = l.remove(at: a); l.insert(t, at: b); return l
        }
        if let l = moved(tabs) { tabs = l; save() } else if let l = moved(privates) { privates = l }
    }

    // MARK: Addresses

    func go(_ typed: String) { if let u = Address.resolve(typed, engine: Engine.named(prefs.engine)) { go(u) } }
    func go(_ u: URL) { typing = false; let t = current; whenOpen(t.isPrivate) { [weak t] in t?.go(u) } }
    /// A link from another app.
    func arrive(_ u: URL) {
        var u = u
        if u.scheme == "aphelion" { guard let s = URLComponents(url: u, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "url" })?.value, let r = Address.site(s) else { return }; u = r }
        guard ["http", "https"].contains(u.scheme ?? "") else { return }
        panel = nil; typing = false
        if !current.isPrivate, current.atHome { current.go(u) } else { newTab(url: u) }
    }
    func leave(for u: URL, from: URL?) { leaving = u }

    func blocks(_ u: URL?) -> Bool { prefs.shield && !prefs.open.contains(Address.host(u)) }
    func setBlocks(_ on: Bool, _ t: Tab) { if on { prefs.open.remove(t.host) } else { prefs.open.insert(t.host) }; t.web?.reload() }

    func tell(_ s: String) {
        noting?.cancel(); withAnimation(Motion.move) { note = s }
        noting = Task { try? await Task.sleep(for: .seconds(2)); if !Task.isCancelled { withAnimation(Motion.move) { note = nil } } }
    }

    // MARK: Forgetting

    func forget(since: Date) async {
        history.remove(since: since); closed = []
        await WKWebsiteDataStore.default().removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: since)
        tell("Deleted")
    }

    // MARK: Remembering

    static let shots: URL = { let u = URL.cachesDirectory.appending(path: "Tabs"); try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true); return u }()
    static func shot(_ id: UUID) -> URL { shots.appending(path: "\(id.uuidString).jpg") }
    private static func read(_ id: UUID) -> UIImage? { UIImage(contentsOfFile: shot(id).path(percentEncoded: false)) }
    /// Read and unpacked away from the main thread, so scrolling among tabs never waits for a picture.
    @concurrent private static func ready(_ id: UUID) async -> UIImage? { let u = await shot(id); return await UIImage(contentsOfFile: u.path(percentEncoded: false))?.byPreparingForDisplay() }
    func keep(_ i: UIImage, for t: Tab) {
        guard !t.isPrivate, file != nil else { return }
        let u = Self.shot(t.id)
        Task.detached(priority: .utility) { try? i.jpegData(compressionQuality: 0.8)?.write(to: u, options: .atomic) }
    }
    func save(now: Bool = false) {
        guard let file else { return }
        saving?.cancel()
        let write = { [self] (f: (Saved, URL) -> Void) in f(Saved(tabs: tabs.map { .init(id: $0.id, url: $0.atHome ? nil : $0.url, title: $0.title, group: $0.group) }, current: current.isPrivate ? newest.id : current.id, groups: groups, group: group), file) }
        if now { write(Files.write); history.save(now: true) } else { saving = Task { try? await Task.sleep(for: .seconds(0.6)); if !Task.isCancelled { write(Files.later) } } }
    }
}

