import Foundation
import Network

/// A tiny web site inside the test, so the tests need no internet.
final class Site: Sendable {
    /// A new one for every run, so several iPhones can be tested at the same time.
    static let port = UInt16.random(in: 20000...40000), home = "localhost:\(port)"
    private let l: NWListener
    init() {
        l = try! NWListener(using: .tcp, on: NWEndpoint.Port(rawValue: Self.port)!)
        l.newConnectionHandler = { c in
            c.start(queue: .global())
            c.receive(minimumIncompleteLength: 1, maximumLength: 16384) { d, _, _, _ in
                let path = String(data: d ?? Data(), encoding: .utf8)?.split(separator: " ").dropFirst().first.map(String.init) ?? "/"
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
        switch path {
        case "/": return page("Garden notes", "#f3efe6", "#24211b", "<p>What grew this year, and what did not.</p><p class=adsbygoogle-box>Buy seeds now</p><a href=/second>Tomatoes</a><a href=/new target=_blank>Beans</a><a href=/file>Seed list</a><a href='javascript:alert(\"Water them.\")'>Reminder</a><img src='http://ad.doubleclick.net/a.gif' alt=''><img src='http://www.google-analytics.com/b.gif' alt=''>" + (1...40).map { "<p>Week \($0). The beans came up before the peas, and the rain stayed away until the evening. Nobody minded.</p>" }.joined())
        case "/second": return page("Tomatoes", "#14302b", "#e9f2ec", "<p>They need sun and patience.</p><a href=/>Back to the garden</a>" + (1...30).map { "<p>Row \($0). Red by August.</p>" }.joined())
        case "/new": return page("Beans", "#fff", "#111", "<p>A new tab.</p>")
        case "/slow": return page("Slow page", "#fff", "#111", "<p>Finally.</p>")
        case "/file": return ("200 OK\r\nContent-Type: text/csv\r\nContent-Disposition: attachment; filename=\"seeds.csv\"", "name,count\nbeans,12\n")
        default: return ("404 Not Found\r\nContent-Type: text/html", "<title>Nothing</title><p>Nothing here")
        }
    }
}
