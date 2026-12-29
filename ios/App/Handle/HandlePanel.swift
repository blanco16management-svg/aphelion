#if HANDLES
import SwiftUI

/// Settings, @handle: your name and what you can do with it, or a way to get one.
struct HandlePanel: View {
    let browser: Browser
    @State private var showing = false
    @State private var copied = false
    @State private var asked: Ask?
    @State private var busy = false
    @State private var wrong: String?
    @State private var reporting: Reported?
    @State private var sheet: String?
    private enum Ask: String, Identifiable { case leave, erase; var id: String { rawValue } }
    private var h: Handles { .shared }

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                Head("@handle").padding(.horizontal, -26)
                if let r = h.removed { removed(r) } else if let me = h.me { mine(me) } else { none }
                part("Other names")
                row("Report a name") { reporting = Reported(name: "") }
                ForEach(h.blocked, id: \.self) { n in
                    HStack { Text("@\(n)").inter(17).lineLimit(1); Spacer(); Button("Unblock") { Feel.step(); withAnimation(Motion.quick) { h.block(n, false) } }.buttonStyle(Quiet(52)).inter(17, 400, Look.mid).accessibilityLabel("Unblock @\(n)") }.frame(minHeight: 52)
                }
                Text(h.blocked.isEmpty ? "On someone’s page you can block their name, in the menu." : "Aphelion doesn’t show the pages of names you blocked. Nobody hears about it.").inter(15, 400, Look.dim).lineSpacing(3).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 4)
                if h.me != nil {
                    part("Take it away")
                    row("Remove from this iPhone") { asked = .leave }
                    row("Delete @handle", Look.red) { asked = .erase }
                    if let wrong { Text(wrong).inter(15, 400, Look.red).lineSpacing(3).frame(maxWidth: .infinity, alignment: .leading) }
                }
                Text("[the maker's name] makes Aphelion and keeps the names on a server. Write to hello@aphelionbrowser.com about anything.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(4).tint(Look.mid).padding(.top, 34)
                HStack(spacing: 28) { Button("Rules") { sheet = "rules" }; Button("Privacy policy") { sheet = "privacy" } }.buttonStyle(Quiet(48)).inter(15, 510, Look.mid).padding(.bottom, 30)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden).modifier(Pulls()).disabled(busy)
        .task { await h.refresh() }
        .confirmationDialog(asked == .erase ? "Delete @\(h.me?.name ?? "")?" : "Remove @\(h.me?.name ?? "") from this iPhone?", isPresented: Binding { asked != nil } set: { if !$0 { asked = nil } }, titleVisibility: .visible, presenting: asked) { a in
            Button(a == .erase ? "Delete @handle" : "Remove", role: .destructive) { go(a) }
        } message: { a in Text(a == .erase ? "Your name, your number and your page are deleted at once, on every device. Someone else can take the name. This can’t be undone." : "You need your recovery code to get it back.") }
        .sheet(item: $reporting) { ReportName(name: $0.name) }
        .sheet(isPresented: Binding { sheet != nil } set: { if !$0 { sheet = nil } }) { Group { if sheet == "rules" { HandleRules() } else { Policy() } }.environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark) }
    }

    @ViewBuilder private func mine(_ me: Handles.Me) -> some View {
        Letters(name: me.name, light: .free, room: 300).padding(.top, 6)
        Text("No. \(me.no.formatted())").inter(17, 400, Look.mid).monospacedDigit().padding(.bottom, 20)
        row("Open your page") { browser.panel = nil; browser.newTab(url: Handles.page(me.name)) }
        row("Share your page") { browser.panel = nil; Task { try? await Task.sleep(for: .milliseconds(380)); browser.sharing = Shared(url: Handles.page(me.name)) } }
        row("Change @handle") { browser.panel = nil; withAnimation(Motion.move) { browser.naming = .change } }
        row(showing ? "Hide recovery code" : "Show recovery code") {
            if showing { withAnimation(Motion.quick) { showing = false; copied = false } } else { Task { if Lock.possible { guard await Lock.ask("Show your recovery code") else { return } }; withAnimation(Motion.move) { showing = true } } }
        }
        if showing, let c = h.code {
            VStack(spacing: 0) {
                CodeWords(code: c)
                Text("Whoever has it has your name. You need it to bring the name to another iPhone or a computer.").inter(15, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(3).padding(.top, 14)
                Button(copied ? "Copied" : "Copy") { CodeWords.copy(c); Feel.done(); copied = true }.buttonStyle(MainButton(small: true)).padding(.top, 14)
            }.padding(.vertical, 16).transition(.opacity)
        }
    }
    private var none: some View {
        VStack(spacing: 0) {
            Text("Like @nova, with a page on the web.\nEverything works without one, too.").inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(4).padding(.top, 4)
            Button("Choose a name") { start(.choose) }.buttonStyle(MainButton()).padding(.top, 24)
            Button("I already have one") { start(.bring) }.buttonStyle(Quiet(52)).inter(17, 400, Look.mid).padding(.top, 4)
        }
    }
    private func removed(_ r: Handles.Removed) -> some View {
        VStack(spacing: 10) {
            Text("@\(r.name) was removed").inter(22, 590)
            Text(r.why).inter(17, 400, Look.mid).lineSpacing(4)
            Text("A person decided this, by the rules for @handles. If you think it’s wrong, write to hello@aphelionbrowser.com within six months. A person looks at it once more. You can also take it to a court.").inter(15, 400, Look.dim).lineSpacing(3)
            Button("OK") { withAnimation(Motion.move) { h.understood() } }.buttonStyle(MainButton(small: true)).padding(.top, 10)
        }.multilineTextAlignment(.center).tint(Look.mid).padding(.top, 6)
    }
    private func start(_ n: Naming) { Feel.touch(); browser.panel = nil; withAnimation(Motion.move) { browser.naming = n } }
    private func go(_ a: Ask) {
        busy = true; wrong = nil
        Task { do throws(Handles.Trouble) { if a == .erase { try await h.erase() } else { try await h.leave() }; Feel.done(); showing = false } catch { Feel.no(); wrong = HandleScreen.why(error, "") }; busy = false }
    }
    private func part(_ t: String) -> some View { Text(t).inter(20, 590).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 34).padding(.bottom, 4) }
    private func row(_ t: String, _ c: Color = Look.text, _ f: @escaping () -> Void) -> some View { Button { Feel.touch(0.4); f() } label: { Text(t).inter(17, 400, c).frame(maxWidth: .infinity, minHeight: 52, alignment: .leading) }.buttonStyle(Quiet()) }
}

struct Reported: Identifiable, Equatable { let name: String; var id: String { name } }

/// Tells the person behind Aphelion that a name isn't all right.
struct ReportName: View {
    @State var name: String
    @State private var why: Handles.Why?
    @State private var note = ""
    @State private var email = ""
    @State private var busy = false
    @State private var wrong: String?
    @State private var sent = false
    @Environment(\.dismiss) private var dismiss
    private var h: Handles { .shared }
    private var who: String { Handles.tidy(name) }

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                Head(sent ? "Thank you" : "Report a name").padding(.horizontal, -26)
                if sent { thanks } else { form }
            }.padding(.horizontal, 26).padding(.bottom, 30).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden).scrollDismissesKeyboard(.interactively).environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark).dynamicTypeSize(...DynamicTypeSize.accessibility1)
    }
    private var form: some View {
        VStack(alignment: .leading, spacing: 0) {
            TextField("", text: $name, prompt: Text("@name").foregroundStyle(Look.dim)).textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.asciiCapable).box().accessibilityLabel("The @handle")
            Text("What is wrong with it?").inter(17, 590).padding(.top, 26).padding(.bottom, 4)
            ForEach(Handles.Why.allCases) { w in
                Button { Feel.step(); withAnimation(Motion.quick) { why = w } } label: { HStack { Text(w.words).inter(17, w == why ? 560 : 400, w == why ? Look.text : Look.mid); Spacer(); Icon("check", 18).foregroundStyle(Look.text).opacity(w == why ? 1 : 0) }.frame(minHeight: 46).contentShape(.rect) }.buttonStyle(Quiet()).accessibilityAddTraits(w == why ? .isSelected : [])
            }
            Text("Tell more, if you want").inter(17, 590).padding(.top, 22).padding(.bottom, 10)
            TextField("", text: $note, axis: .vertical).lineLimit(3...8).inter(17).padding(.horizontal, 18).padding(.vertical, 14).background(Color(hex: 0x222326), in: .rect(cornerRadius: 16)).accessibilityLabel("Tell more")
            if why == .illegal { Text("Say which law and in which country, if you know.").inter(15, 400, Look.dim).padding(.top, 8) }
            Text("Your mail address, if you want an answer").inter(17, 590).padding(.top, 22).padding(.bottom, 10)
            TextField("", text: $email).textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.emailAddress).textContentType(.emailAddress).box().accessibilityLabel("Your mail address")
            Text("A person reads it, usually within two days. The one with the name doesn’t hear who you are.").inter(15, 400, Look.dim).lineSpacing(3).padding(.top, 14)
            if let wrong { Text(wrong).inter(15, 400, Look.red).padding(.top, 14) }
            Button { send() } label: { Text(busy ? "One moment" : "Send report").frame(maxWidth: .infinity) }.buttonStyle(MainButton(wide: true)).disabled(busy || why == nil || !Handles.good(who)).opacity(why == nil || !Handles.good(who) ? 0.4 : 1).padding(.top, 24)
        }
    }
    private var thanks: some View {
        VStack(spacing: 0) {
            Text(email.isEmpty ? "Your report has arrived." : "Your report has arrived. The answer comes by mail.").inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(4)
            if !h.blocks(who) { Button("Block @\(who)") { Feel.step(); h.block(who); dismiss() }.buttonStyle(Quiet(52)).inter(17, 510).padding(.top, 14) }
            Button("Done") { dismiss() }.buttonStyle(MainButton()).padding(.top, 14)
        }
    }
    private func send() {
        guard let why else { return }; busy = true; wrong = nil
        Task { do throws(Handles.Trouble) { try await h.report(who, why, note: note, email: email.trimmingCharacters(in: .whitespaces)); Feel.done(); withAnimation(Motion.move) { sent = true } } catch { Feel.no(); wrong = HandleScreen.why(error, who) }; busy = false }
    }
}

/// In the menu, when you are on somebody's page.
struct NameRows: View {
    let browser: Browser, name: String
    let row: (String, String, @escaping () -> Void) -> AnyView
    var body: some View {
        row("alert", "Report @\(name)") { browser.panel = nil; Task { try? await Task.sleep(for: .milliseconds(380)); browser.reporting = Reported(name: name) } }
        if Handles.shared.me?.name != name { row("x", "Block @\(name)") { browser.panel = nil; Handles.shared.block(name); browser.current.reload() } }
    }
}
#endif
