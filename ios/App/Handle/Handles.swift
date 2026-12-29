#if HANDLES
import SwiftUI
import Security

/// @handles: a name of your own, if you want one. Everything about them is in this folder and behind the switch HANDLES,
/// so Aphelion can be built without them.
///
/// The server hears a name, a key and a code, and nothing about the phone. It is only asked when you do something with a name.
@Observable final class Handles {
    static let shared = Handles()

    nonisolated struct Me: Codable, Equatable, Sendable { var name: String, no: Int }
    /// The owner took a name away, and says why.
    nonisolated struct Removed: Codable, Equatable, Sendable { let name: String, why: String }
    private(set) var me: Me? { didSet { Self.keep(me, "handle.me") } }
    private(set) var removed: Removed? { didSet { Self.keep(removed, "handle.removed") } }
    /// People whose pages you don't want to see. Only this iPhone knows.
    private(set) var blocked: [String] { didSet { UserDefaults.standard.set(blocked, forKey: "handle.blocked") } }
    @ObservationIgnored private let vault: Vault
    @ObservationIgnored private let wire: Wire

    init(vault: Vault = Vault(), wire: @escaping Wire = Handles.internet) {
        self.vault = vault; self.wire = wire; let d = UserDefaults.standard
        me = d.data(forKey: "handle.me").flatMap { try? JSONDecoder().decode(Me.self, from: $0) }
        removed = d.data(forKey: "handle.removed").flatMap { try? JSONDecoder().decode(Removed.self, from: $0) }
        blocked = d.stringArray(forKey: "handle.blocked") ?? []
    }
    private static func keep<T: Encodable>(_ v: T?, _ k: String) { if let v, let d = try? JSONEncoder().encode(v) { UserDefaults.standard.set(d, forKey: k) } else { UserDefaults.standard.removeObject(forKey: k) } }

    // MARK: Names

    nonisolated static let least = 4, most = 20
    /// Small letters, numbers, and _ in between. The same rule as on the server.
    nonisolated static func good(_ n: String) -> Bool { n.wholeMatch(of: /[a-z0-9](?:[a-z0-9_]{0,18}[a-z0-9])?/) != nil && !n.contains("__") }
    /// What you typed, as a name can be written.
    nonisolated static func tidy(_ s: String) -> String { String(s.lowercased().filter { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "_") }.prefix(most)) }

    nonisolated enum Trouble: Error, Equatable { case taken, rude, short, slow, away, code, vault, key, who, email, removed(Removed) }

    /// Is it free? If not, up to three that are.
    func look(_ name: String) async throws(Trouble) -> (free: Bool, ideas: [String]) {
        let a = try await ask("GET", "name/\(name)")
        if a.rude == true { throw .rude }
        return (a.free == true, a.ideas ?? [])
    }
    /// The key is kept before anyone else hears of it. If the answer gets lost on the way, the same key asks again.
    func take(_ name: String) async throws(Trouble) {
        let old = vault.read(), k = old ?? Secret(); guard old != nil || vault.write(k) else { throw .vault }
        do {
            let a = try await ask("POST", "me", ["name": name, "key": k.key, "code": k.code]); try mine(a)
        } catch {
            if case .key = error { try mine(await ask("GET", "me", key: k.key)); return }
            // A clear no: there is no name, so there is nothing to keep.
            if old == nil, error != .away { vault.erase() }
            throw error
        }
    }
    func rename(_ name: String) async throws(Trouble) { guard let k = vault.read() else { throw .key }; try mine(await ask("POST", "me/name", ["name": name], key: k.key)) }
    /// The recovery code brings a name to this iPhone. The other devices keep it too.
    func bring(_ code: String) async throws(Trouble) {
        var k = Secret(); k.code = Secret.typed(code)
        let a = try await ask("POST", "me/recover", ["code": k.code, "key": k.key])
        guard vault.write(k) else { throw .vault }
        try mine(a)
    }
    /// The code with a - after every fifth, or nothing if there is no name here.
    var code: String? { vault.read().map { Secret.spaced($0.code) } }
    /// Your name is as it is on the server, also when you changed it on a computer. Asked when you open its page in Settings.
    func refresh() async {
        guard let k = vault.read() else { if me != nil { me = nil }; return }
        do { try mine(await ask("GET", "me", key: k.key)) } catch { if error == .key || error.isRemoved { gone(error) } }
    }
    /// Everything about it is deleted on the server, and then here.
    func erase() async throws(Trouble) {
        guard let k = vault.read() else { me = nil; return }
        do { _ = try await ask("DELETE", "me", key: k.key) } catch { guard error == .key || error.isRemoved else { throw error } }
        me = nil; vault.erase()
    }
    /// Only this iPhone forgets it.
    func leave() async throws(Trouble) {
        guard let k = vault.read() else { me = nil; return }
        do { _ = try await ask("POST", "me/leave", [:], key: k.key) } catch { guard error == .key || error.isRemoved else { throw error } }
        me = nil; vault.erase()
    }
    func understood() { removed = nil }
    private func gone(_ t: Trouble) { me = nil; vault.erase(); if case .removed(let r) = t { removed = r } }
    private func mine(_ a: Answer) throws(Trouble) { guard let n = a.name, let no = a.no else { throw .away }; removed = nil; me = Me(name: n, no: no) }

    // MARK: Other people

    /// Pages at Aphelion's website that are not somebody's.
    nonisolated private static let ours: Set<String> = ["download", "help", "privacy", "support", "terms", "report", "hit", "free", "index", "about", "news", "press", "contact", "blog", "security", "status", "legal", "rules", "invite"]
    /// Whose page this is, if it is somebody's.
    nonisolated static func whose(_ u: URL?) -> String? {
        guard let u, ["aphelionbrowser.com", "www.aphelionbrowser.com"].contains(u.host()?.lowercased()) else { return nil }
        let p = u.path().replacing("%40", with: "@").split(separator: "/"); guard p.count == 1, let f = p.first else { return nil }
        let n = f.lowercased().trimmingPrefix("@"); return good(String(n)) && !ours.contains(String(n)) ? String(n) : nil
    }
    static func page(_ n: String) -> URL { URL(string: "https://aphelionbrowser.com/\(n)")! }
    func blocks(_ n: String) -> Bool { blocked.contains(n) }
    func block(_ n: String, _ on: Bool = true) { blocked.removeAll { $0 == n }; if on { blocked.append(n); blocked.sort() } }

    enum Why: String, CaseIterable, Identifiable {
        case hate, rude, pretend, `private`, illegal, other
        var id: String { rawValue }
        var words: String { switch self { case .hate: "Hate or a threat"; case .rude: "Rude or sexual"; case .pretend: "Pretends to be someone"; case .private: "Shows private details"; case .illegal: "Against the law"; case .other: "Something else" } }
    }
    func report(_ name: String, _ why: Why, note: String, email: String) async throws(Trouble) { _ = try await ask("POST", "report", ["name": name, "why": why.rawValue, "note": note, "email": email]) }

    // MARK: The server

    /// Asks the server: how, where, what, and with which key. Nil when there was no answer.
    typealias Wire = @Sendable (_ how: String, _ path: String, _ body: Data?, _ key: String?) async -> (Int, Data)?
    nonisolated private struct Answer: Decodable, Sendable { var error: String?, free: Bool?, rude: Bool?, ideas: [String]?, name: String?, no: Int?, removed: Removed? }

    private func ask(_ how: String, _ path: String, _ body: [String: String]? = nil, key: String? = nil) async throws(Trouble) -> Answer {
        guard let (status, d) = await wire(how, path, body.flatMap { try? JSONEncoder().encode($0) }, key), let a = try? JSONDecoder().decode(Answer.self, from: d) else { throw .away }
        guard status != 200 else { return a }
        if let r = a.removed { throw .removed(r) }
        switch a.error { case "taken": throw a.rude == true ? .rude : .taken; case "name", "short": throw .short; case "slow": throw .slow; case "code": throw .code; case "key", "have": throw .key; case "who": throw .who; case "email": throw .email; default: throw .away }
    }
    /// A connection of its own that keeps nothing. It says that this is Aphelion, and not which version, which iPhone or which language.
    nonisolated private static let line: URLSession = {
        let c = URLSessionConfiguration.ephemeral; c.httpCookieStorage = nil; c.urlCache = nil; c.httpShouldSetCookies = false; c.timeoutIntervalForRequest = 12; c.waitsForConnectivity = false
        // DNT: the server then doesn't note that you were here today.
        c.httpAdditionalHeaders = ["User-Agent": "Aphelion", "Accept-Language": "en", "DNT": "1"]; return URLSession(configuration: c)
    }()
    nonisolated static let internet: Wire = { how, path, body, key in
        #if DEBUG
        if let near = UserDefaults.standard.string(forKey: "aphelion.handles") { return await Rehearsal.wire(near, how, path, body, key) }
        #endif
        var r = URLRequest(url: URL(string: "https://api.aphelionbrowser.com/\(path)")!); r.httpMethod = how; r.httpBody = body
        if body != nil { r.setValue("application/json", forHTTPHeaderField: "Content-Type") }
        if let key { r.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization") }
        guard let (d, a) = try? await line.data(for: r), let h = a as? HTTPURLResponse else { return nil }
        return (h.statusCode, d)
    }
}
extension Handles.Trouble { var isRemoved: Bool { if case .removed = self { true } else { false } } }

/// What makes the name yours: a key for this iPhone, and the recovery code, which is the same on all your devices.
/// The server only knows a hash of each. The code is long enough that a key for syncing can be made from it later, without telling the server anything new.
nonisolated struct Secret: Codable, Equatable, Sendable {
    var key: String, code: String
    static let letters = Array("0123456789ABCDEFGHJKMNPQRSTVWXYZ")
    init() { var g = SystemRandomNumberGenerator(); key = (0..<32).map { _ in String(format: "%02x", UInt8.random(in: 0...255, using: &g)) }.joined(); code = String((0..<20).map { _ in Self.letters[Int.random(in: 0..<32, using: &g)] }) }
    /// 0 and O are the same when you type it by hand, and so are 1, I and L.
    static func typed(_ s: String) -> String { String(s.uppercased().compactMap { c in switch c { case "O": "0"; case "I", "L": "1"; default: letters.contains(c) ? c : nil } }.prefix(20)) }
    static func spaced(_ c: String) -> String { stride(from: 0, to: c.count, by: 5).map { String(Array(c)[$0..<min(c.count, $0 + 5)]) }.joined(separator: "-") }
}

/// The iPhone's keychain. Only on this iPhone, not in its backup, and only while it is unlocked.
struct Vault: Sendable {
    var service = "se.aphelion.handle"
    private var one: [CFString: Any] { [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: "me", kSecUseDataProtectionKeychain: true] }
    func read() -> Secret? {
        var q = one, r: CFTypeRef?; q[kSecReturnData] = true
        guard SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess, let d = r as? Data else { return nil }
        return try? JSONDecoder().decode(Secret.self, from: d)
    }
    @discardableResult func write(_ s: Secret) -> Bool {
        guard let d = try? JSONEncoder().encode(s) else { return false }
        erase(); var q = one; q[kSecValueData] = d; q[kSecAttrAccessible] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
    }
    func erase() { SecItemDelete(one as CFDictionary) }
}
#endif
