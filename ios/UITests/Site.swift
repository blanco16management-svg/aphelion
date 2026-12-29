import Foundation
import Network
import Synchronization

/// A tiny web site inside the test, so the tests need no internet.
final class Site: Sendable {
    /// A new one for every run, so several iPhones can be tested at the same time.
    static let port = UInt16.random(in: 20000...40000), home = "localhost:\(port)"
    private let l: NWListener
    private static let broken = Mutex<Set<String>>([])
    init() {
        l = try! NWListener(using: .tcp, on: NWEndpoint.Port(rawValue: Self.port)!)
        l.newConnectionHandler = { c in
            c.start(queue: .global())
            c.receive(minimumIncompleteLength: 1, maximumLength: 16384) { d, _, _, _ in
                let said = String(data: d ?? Data(), encoding: .utf8) ?? ""
                if let (status, body) = Names.answer(said) { c.send(content: Data("HTTP/1.1 \(status) X\r\nContent-Type: application/json\r\nContent-Length: \(body.utf8.count)\r\nConnection: close\r\n\r\n\(body)".utf8), isComplete: true, completion: .contentProcessed { _ in c.cancel() }); return }
                let path = String(data: d ?? Data(), encoding: .utf8)?.split(separator: " ").dropFirst().first.map(String.init) ?? "/"
                // The first time it breaks off in the middle, the second time it is whole.
                if path.hasPrefix("/half"), Self.broken.withLock({ $0.insert(path).inserted }) {
                    c.send(content: Data("HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nContent-Disposition: attachment; filename=\"half.csv\"\r\nContent-Length: 900000\r\n\r\nname,count\n".utf8), completion: .contentProcessed { _ in DispatchQueue.global().asyncAfter(deadline: .now() + 0.6) { c.cancel() } }); return
                }
                let reply = { @Sendable in let (head, body) = Self.answer(path); c.send(content: Data("HTTP/1.1 \(head)\r\nContent-Length: \(body.utf8.count)\r\nConnection: close\r\n\r\n\(body)".utf8), completion: .contentProcessed { _ in c.cancel() }) }
                if path == "/slow" { DispatchQueue.global().asyncAfter(deadline: .now() + 2.5, execute: reply) } else { reply() }
            }
        }
        l.start(queue: .global())
    }
    func stop() { l.cancel() }

    static func answer(_ path: String) -> (String, String) {
        let html = "200 OK\r\nContent-Type: text/html; charset=utf-8"
        func page(_ title: String, _ bg: String, _ fg: String, _ body: String) -> (String, String) { (html, "<!doctype html><title>\(title)</title><meta name=viewport content='width=device-width'><style>body{margin:0;padding:24px;font:18px/1.6 Georgia,serif;background:\(bg);color:\(fg)}a{color:inherit;display:block;padding:14px 0}h1{font-size:32px;line-height:1.15}</style><h1>\(title)</h1>\(body)") }
        switch path.split(separator: "?").first.map(String.init) ?? "/" {
        case "/": return page("Garden notes", "#f3efe6", "#24211b", "<p>What grew this year, and what did not.</p><p class=adsbygoogle-box>Buy seeds now</p><a href=/second>Tomatoes</a><a href=/new target=_blank>Beans</a><a href=/file>Seed list</a><a href='javascript:alert(\"Water them.\")'>Reminder</a><img src='http://ad.doubleclick.net/a.gif' alt=''><img src='http://www.google-analytics.com/b.gif' alt=''>" + (1...40).map { "<p>Week \($0). The beans came up before the peas, and the rain stayed away until the evening. Nobody minded.</p>" }.joined())
        case "/second": return page("Tomatoes", "#14302b", "#e9f2ec", "<p>They need sun and patience.</p><a href=/>Back to the garden</a>" + (1...30).map { "<p>Row \($0). Red by August.</p>" }.joined())
        case "/new": return page("Beans", "#fff", "#111", "<p>A new tab.</p>")
        case "/film": return page("Film", "#f4f1ea", "#222", "<style>#d{height:180px;background:#135;color:#fff;font-size:28px}button{font-size:28px;padding:18px}</style><button onclick='d.requestFullscreen()'>Full screen</button><div id=d onclick='document.exitFullscreen()'><p id=w></p></div><script>const f=()=>w.textContent=(document.fullscreenElement?'Full ':'Page ')+innerWidth;f();setInterval(f,200)</script>")
        case "/when": return page("When", "#fff", "#111", "<p>Opened at \(Int(Date().timeIntervalSince1970 * 1000))</p>" + (1...30).map { "<p>Row \($0).</p>" }.joined())
        case "/who": return page("Who", "#fff", "#111", "<p id=w></p><script>w.textContent=/Macintosh/.test(navigator.userAgent)?'A computer':'A phone'</script>")
        case "/slow": return page("Slow page", "#fff", "#111", "<p>Finally.</p>")
        case "/half": return ("200 OK\r\nContent-Type: text/csv\r\nContent-Disposition: attachment; filename=\"half.csv\"", "name,count\nbeans,12\n")
        case "/file": return ("200 OK\r\nContent-Type: text/csv\r\nContent-Disposition: attachment; filename=\"seeds.csv\"", "name,count\nbeans,12\n")
        default: return ("404 Not Found\r\nContent-Type: text/html", "<title>Nothing</title><p>Nothing here")
        }
    }
}

/// Aphelion's name server, as small as it gets. The real one has tests of its own.
enum Names {
    struct Person { var name: String, no: Int, code: String, keys: Set<String> }
    struct All { var people = [Person(name: "nova", no: 2, code: "7K3M9QX2TDWA4HZR5VBN", keys: ["else"])], removed: [String: String] = [:], next = 214, reports: [String] = [] }
    static let all = Mutex(All())
    static func answer(_ said: String) -> (Int, String)? {
        let first = said.split(separator: "\r\n").first?.split(separator: " ").map(String.init) ?? []; guard first.count > 1, ["/me", "/name", "/report"].contains(where: { first[1].hasPrefix($0) }) else { return nil }
        let key = said.firstMatch(of: /Bearer ([0-9a-f]+)/).map { String($0.1) } ?? "", body = said.range(of: "\r\n\r\n").flatMap { try? JSONDecoder().decode([String: String].self, from: Data(said[$0.upperBound...].utf8)) } ?? [:]
        func tell(_ p: Person) -> (Int, String) { (200, "{\"no\":\(p.no),\"name\":\"\(p.name)\",\"invited\":0,\"joined\":\"2026-12\"}") }
        return all.withLock { s in
            let me = s.people.firstIndex { $0.keys.contains(key) }, n = body["name"] ?? ""
            switch (first[0], first[1]) {
            case ("GET", let p) where p.hasPrefix("/name/"):
                let n = String(p.dropFirst(6)); if n.hasPrefix("rude") { return (200, "{\"free\":false,\"rude\":true,\"ideas\":[]}") }
                return s.people.contains { $0.name == n } ? (200, "{\"free\":false,\"ideas\":[\"its\(n)\",\"\(n)hq\"]}") : (200, "{\"free\":true}")
            case ("GET", "/me"): if let me { return tell(s.people[me]) }; return (401, s.removed[key].map { "{\"error\":\"key\",\"removed\":{\"name\":\"\($0)\",\"why\":\"It pretends to be someone else.\"}}" } ?? "{\"error\":\"key\"}")
            case ("POST", "/me"):
                // Nothing about the phone may come along.
                guard Set(body.keys) == ["name", "key", "code"], !s.people.contains(where: { $0.name == n }) else { return (409, "{\"error\":\"taken\"}") }
                s.people.append(Person(name: n, no: s.next, code: body["code"]!, keys: [body["key"]!])); s.next += 1; return tell(s.people.last!)
            case ("POST", "/me/name"): guard let me else { return (401, "{\"error\":\"key\"}") }; s.people[me].name = n; return tell(s.people[me])
            case ("POST", "/me/recover"): guard let i = s.people.firstIndex(where: { $0.code == body["code"] }) else { return (404, "{\"error\":\"code\"}") }; s.people[i].keys.insert(body["key"]!); return tell(s.people[i])
            case ("POST", "/me/leave"): if let me { s.people[me].keys.remove(key) }; return (200, "{\"left\":true}")
            case ("DELETE", "/me"): if let me { s.people.remove(at: me) }; return (200, "{\"gone\":true}")
            case ("POST", "/report"): guard s.people.contains(where: { $0.name == n }) else { return (404, "{\"error\":\"who\"}") }; s.reports.append("\(n) \(body["why"] ?? "")"); return (200, "{\"got\":true}")
            default: return (404, "{\"error\":\"nothing here\"}")
            }
        }
    }
    /// The owner takes a name away.
    static func remove(_ n: String) { all.withLock { s in if let i = s.people.firstIndex(where: { $0.name == n }) { for k in s.people[i].keys { s.removed[k] = n }; s.people.remove(at: i) } } }
    static var reports: [String] { all.withLock { $0.reports } }
    static func reset() { all.withLock { $0 = All() } }
}
