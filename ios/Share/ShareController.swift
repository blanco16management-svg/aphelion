import SwiftUI
import UniformTypeIdentifiers

/// "Open in Aphelion", in the share menu of other apps. It takes the link, opens Aphelion with it and is gone. Nothing is saved or sent.
final class ShareController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad(); overrideUserInterfaceStyle = .dark; view.backgroundColor = UIColor(Look.bg)
        Task {
            let u = await link(), h = UIHostingController(rootView: Pass(link: u) { [weak self] in self?.extensionContext?.completeRequest(returningItems: nil) })
            h.view.backgroundColor = .clear; addChild(h); view.addSubview(h.view); h.view.frame = view.bounds; h.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]; h.didMove(toParent: self)
        }
    }
    private func link() async -> URL? {
        for i in (extensionContext?.inputItems as? [NSExtensionItem]) ?? [] { for p in i.attachments ?? [] where p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let u = try? await p.loadItem(forTypeIdentifier: UTType.url.identifier) as? URL, ["http", "https"].contains(u.scheme?.lowercased() ?? "") { return u }
        } }
        return nil
    }
}

/// Usually only there for a blink. If iOS doesn't let it through by itself, you press the button.
private struct Pass: View {
    let link: URL?, done: () -> Void
    @Environment(\.openURL) private var open
    @State private var asked = false
    private var door: URL? { link.flatMap { var c = URLComponents(); c.scheme = "aphelion"; c.host = "open"; c.queryItems = [URLQueryItem(name: "url", value: $0.absoluteString)]; return c.url } }
    var body: some View {
        VStack(spacing: 12) {
            if asked {
                Text(link == nil ? "No link to open" : link?.host() ?? "").inter(28, 590).multilineTextAlignment(.center).lineLimit(2).minimumScaleFactor(0.6)
                Text(link == nil ? "Aphelion opens web pages." : "Open this page in Aphelion.").inter(17, 400, Look.dim).multilineTextAlignment(.center)
                if link != nil { Button("Open", action: go).buttonStyle(MainButton()).padding(.top, 18) }
                Button("Cancel", action: done).buttonStyle(Quiet()).inter(17, 400, Look.dim).frame(minHeight: 44)
            }
        }
        .padding(28).frame(maxWidth: .infinity, maxHeight: .infinity)
        .task { if link != nil { go(); try? await Task.sleep(for: .seconds(1)) }; asked = true }
    }
    private func go() { if let door { open(door) { if $0 { done() } } } }
}
