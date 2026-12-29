#if HANDLES
import SwiftUI
import UniformTypeIdentifiers

/// What you came for: a name, another one, or the one you already have.
enum Naming: String, Identifiable { case choose, change, bring; var id: String { rawValue } }

/// The whole screen for a name of your own. You type it over your galaxy, hold, and a wave runs through all of it.
struct HandleScreen: View {
    let browser: Browser, stage: Stage, how: Naming
    /// Yes when there is a name now.
    let leave: (Bool) -> Void
    private enum Part { case name, code, mine, secret }
    @State private var part = Part.name
    @State private var sky = Galaxy()
    @State private var sparks = Sparks()
    @State private var name = ""
    @State private var code = ""
    @State private var light = Letters.Light.dim
    @State private var words: String?
    @State private var bad = false
    @State private var ideas: [String] = []
    @State private var noes = 0
    @State private var busy = false
    @State private var old = false
    @State private var copied = false
    @State private var counted = 0
    @State private var sheet: Paper?
    @FocusState private var on: Bool
    private enum Paper: String, Identifiable { case rules, privacy; var id: String { rawValue } }
    private var h: Handles { .shared }
    private var changing: Bool { how == .change }

    var body: some View {
        let s = stage.size, wide = s.width > s.height * 1.15, room = min(s.width - max(40, stage.safe.leading + stage.safe.trailing + 40), 620)
        ZStack {
            Look.bg.ignoresSafeArea()
            SpaceView(galaxy: sky, sparks: sparks, running: stage.awake) {}.ignoresSafeArea().ignoresSafeArea(.keyboard).accessibilityHidden(true)
            VStack(spacing: 0) {
                head
                // With large text or a phone on its side there is less room than words. Then they scroll. It is always the same view, because another one would close the keyboard.
                GeometryReader { g in ScrollView { inside(room, wide).frame(minHeight: g.size.height) }.scrollIndicators(.hidden).scrollBounceBehavior(.basedOnSize).scrollDismissesKeyboard(.interactively) }
                foot.padding(.top, 10).padding(.bottom, 12)
            }.padding(.horizontal, 20).frame(maxWidth: 660)
        }
        .animation(Motion.move, value: part).animation(Motion.quick, value: words).animation(Motion.quick, value: ideas)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal).accessibilityAction(.escape) { if part != .secret { leave(h.me != nil) } }
        .onAppear { sky.goal = seat(0); sky.settle(); part = how == .bring ? .code : .name; Task { try? await Task.sleep(for: .milliseconds(350)); if part == .name || part == .code { on = true } } }
        .task { await welcome() }
        .onChange(of: stage.size) { sky.goal = seat(0) }.onChange(of: part) { sky.goal = seat(0) }
        .task(id: name) { await look() }
        .sheet(item: $sheet) { p in Group { if p == .rules { HandleRules() } else { Policy() } }.environment(\.shut, nil).presentationBackground(Look.card).preferredColorScheme(.dark) }
        .preferredColorScheme(.dark)
    }

    // MARK: What is on it

    private var head: some View {
        HStack {
            if part == .name, !changing { Button("I already have one") { Feel.touch(0.4); say(nil); part = .code; on = true }.buttonStyle(Quiet(44)).inter(17, 510) }
            if part == .code, how != .bring { Button { say(nil); part = .name; on = true } label: { Icon("back", 24).foregroundStyle(Look.mid).frame(width: 44, height: 44, alignment: .leading).contentShape(.rect) }.accessibilityLabel("Back") }
            Spacer()
            if part == .name || part == .code { Button { Feel.touch(0.4); on = false; leave(false) } label: { Icon("x").foregroundStyle(Look.mid).frame(width: 44, height: 44, alignment: .trailing).contentShape(.rect) }.accessibilityLabel("Close") }
        }.buttonStyle(Quiet()).frame(height: 44).disabled(busy)
    }

    @ViewBuilder private func inside(_ room: CGFloat, _ wide: Bool) -> some View {
        VStack(spacing: 0) {
            Spacer(minLength: 0)
            switch part {
            case .name:
                Text(changing ? "Choose a new @handle" : "Choose your @handle").inter(28, 590).lineLimit(1).minimumScaleFactor(0.6).accessibilityAddTraits(.isHeader)
                write(room)
                under
            case .code:
                Text("Type your recovery code").inter(28, 590).lineLimit(1).minimumScaleFactor(0.6).accessibilityAddTraits(.isHeader)
                Text("It’s on the device that has your name.\nOpen its settings there, under @handle.").inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(4).padding(.top, 10)
                TextField("", text: Binding { code } set: { let c = Secret.spaced(Secret.typed($0)); if c != code { code = c; say(nil) } }, prompt: Text("XXXXX-XXXXX-XXXXX-XXXXX").foregroundStyle(Look.dim))
                    .textInputAutocapitalization(.characters).autocorrectionDisabled().keyboardType(.asciiCapable).focused($on).submitLabel(.go).onSubmit(bring).multilineTextAlignment(.center).box().padding(.top, 24).frame(maxWidth: 400).accessibilityLabel("Recovery code")
                note.frame(minHeight: 48)
            case .mine:
                Letters(name: h.me?.name ?? name, light: .free, room: room).accessibilityAddTraits(.isHeader)
                Text("No. \(counted.formatted())").inter(20, 510, Look.mid).monospacedDigit().contentTransition(.numericText(value: Double(counted))).opacity(counted == 0 ? 0 : 1).padding(.top, 2)
                Text(back ? "Welcome back." : "It’s yours.").inter(17, 400, Look.mid).padding(.top, 14)
            case .secret:
                Text("Your recovery code").inter(28, 590).lineLimit(1).minimumScaleFactor(0.6).accessibilityAddTraits(.isHeader)
                CodeWords(code: h.code ?? "").padding(.top, 26)
                Text("Keep it somewhere safe. It’s the only way to bring @\(h.me?.name ?? "") to another device, and nobody can give you a new one.").inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(4).padding(.top, 26).frame(maxWidth: 420)
                if !wide { Spacer(minLength: 0) }
            }
            Spacer(minLength: 0)
        }.frame(maxWidth: .infinity).transition(.opacity)
    }

    /// The letters you see are drawn. The field you type in lies over them, and only VoiceOver notices it.
    private func write(_ room: CGFloat) -> some View {
        Letters(name: name, light: light, room: room, writing: on && !busy, noes: noes).accessibilityHidden(true)
            .overlay {
                TextField("", text: Binding { name } set: { type($0) }).textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.asciiCapable).textContentType(.init(rawValue: "")).focused($on).submitLabel(.done)
                    .font(.system(size: 40)).foregroundStyle(.clear).tint(.clear).multilineTextAlignment(.center).frame(maxHeight: .infinity).contentShape(.rect).disabled(busy)
                    .accessibilityLabel(changing ? "New @handle" : "Your @handle").accessibilityHint("At least 4 letters or numbers")
            }.padding(.top, 2)
    }
    @ViewBuilder private var under: some View {
        VStack(spacing: 6) {
            note.padding(.top, 6)
            if !ideas.isEmpty { Flow(space: 8, line: 2) { ForEach(ideas, id: \.self) { i in Button { Feel.touch(0.5); type(i) } label: { Text("@\(i)").inter(15, 510).padding(.horizontal, 14).frame(height: 38).background(Look.raised, in: .capsule).padding(.vertical, 3) }.buttonStyle(Quiet()) } }.transition(.opacity) }
        }.frame(minHeight: ideas.isEmpty ? 48 : 84, alignment: .top)
        if !changing {
            Flow(space: 20) {
                Button { Feel.step(); withAnimation(Motion.quick) { old.toggle() } } label: {
                    HStack(spacing: 10) {
                        ZStack { Circle().fill(old ? Look.text : Look.raised); Circle().strokeBorder(Look.dim, lineWidth: 1.5).opacity(old ? 0 : 1); Icon("check", 14).foregroundStyle(Look.bg).opacity(old ? 1 : 0).scaleEffect(old ? 1 : 0.4) }.frame(width: 24, height: 24)
                        Text("I’m 16 or older").inter(15, 510, old ? Look.text : Look.mid)
                    }.frame(height: 44)
                }.accessibilityLabel("I’m 16 or older").accessibilityAddTraits(old ? [.isToggle, .isSelected] : .isToggle)
                Button("Rules") { sheet = .rules }.inter(15, 400, Look.dim)
                Button("Privacy") { sheet = .privacy }.inter(15, 400, Look.dim)
            }.buttonStyle(Quiet(44)).padding(.top, 4)
        }
    }
    private var note: some View {
        Text(words ?? hint).inter(15, 400, bad ? Look.red : Look.mid).multilineTextAlignment(.center).lineSpacing(3).fixedSize(horizontal: false, vertical: true).contentTransition(.opacity).frame(maxWidth: 420)
    }
    private var hint: String {
        switch part {
        case .name where changing: "@\(h.me?.name ?? "") is free for others as soon as you change it."
        case .name: name.isEmpty ? "Everyone can see it. [the maker's name], who makes Aphelion, keeps it on a server." : ""
        default: ""
        }
    }

    @ViewBuilder private var foot: some View {
        switch part {
        case .name: Hold(text: changing ? "Hold to change" : "Hold to claim", on: light == .free && (old || changing), busy: busy, going: hold, done: claim)
        case .code: Button { bring() } label: { Text(busy ? "One moment" : "Log in").frame(maxWidth: .infinity) }.buttonStyle(MainButton(wide: true)).frame(maxWidth: 400).disabled(!whole || busy).opacity(whole ? 1 : 0.4)
        case .mine: Button { Feel.touch(); if how == .choose, !back { part = .secret } else { leave(true) } } label: { Text(how == .choose && !back ? "Continue" : "Done").frame(maxWidth: .infinity) }.buttonStyle(MainButton(wide: true)).frame(maxWidth: 400)
        case .secret:
            VStack(spacing: 4) {
                Button { h.code.map(CodeWords.copy); Feel.done(); copied = true } label: { Text(copied ? "Copied" : "Copy").frame(maxWidth: .infinity) }.buttonStyle(MainButton(wide: true)).frame(maxWidth: 400)
                Button("Done") { Feel.touch(); leave(true) }.buttonStyle(Quiet(48)).inter(17, 400, Look.mid)
            }
        }
    }
    /// The name was there before: from a computer, or from before Aphelion was deleted.
    @State private var back = false
    private var whole: Bool { Secret.typed(code).count == 20 }

    // MARK: What happens

    private func say(_ t: String?, bad b: Bool = false) { words = t; bad = b; if b, let t { AccessibilityNotification.Announcement(t).post() } }
    private func type(_ s: String) {
        let n = Handles.tidy(s); guard n != name else { return }
        name = n; light = .dim; ideas = []; Feel.touch(0.3); sky.ring(0.16)
        say(n.isEmpty ? nil : n.count < Handles.least ? "At least 4 characters" : !Handles.good(n) ? "_ goes between letters, one at a time" : "")
    }
    /// A moment after the last letter, the server says if it's free.
    private func look() async {
        let n = name; guard part == .name, n.count >= Handles.least, Handles.good(n), n != h.me?.name else { if !name.isEmpty, n == h.me?.name { say("@\(n) is already yours") }; return }
        try? await Task.sleep(for: .milliseconds(420)); guard !Task.isCancelled else { return }
        do throws(Handles.Trouble) {
            let a = try await h.look(n); guard !Task.isCancelled, n == name else { return }
            if a.free { light = .free; say("@\(n) is free"); AccessibilityNotification.Announcement("@\(n) is free").post(); Feel.light(); sky.ring(0.7) } else { no(.taken, n); ideas = a.ideas }
        } catch { if !Task.isCancelled, n == name { no(error, n) } }
    }
    private func no(_ t: Handles.Trouble, _ n: String) {
        if t != .away, t != .slow { light = .no; noes += 1 }
        Feel.no(); say(Self.why(t, n), bad: true)
    }
    static func why(_ t: Handles.Trouble, _ n: String) -> String {
        switch t {
        case .taken: "@\(n) is taken"
        case .rude: "This name isn’t allowed"
        case .short: "At least 4 characters"
        case .slow: "That was a lot at once. Wait a minute and try again."
        case .code: "Nobody has this code. Look at it once more."
        case .vault: "The iPhone couldn’t save the key. Unlock it and try again."
        case .key: "This iPhone doesn’t have the name any more."
        case .who: "Nobody has this name"
        case .email: "That isn’t a mail address"
        case .removed(let r): "@\(r.name) was removed. \(r.why)"
        case .away: "No answer from Aphelion’s server. Check your internet and try again."
        }
    }
    /// The longer you hold, the closer you get and the faster it turns.
    private func hold(_ p: Double) { sky.speed = p > 0 ? 2.2 : 3.2; sky.hurry = p * p * 2.4; sky.goal = seat(p) }

    private func claim() {
        let n = name; busy = true; on = false; say("")
        Task {
            do throws(Handles.Trouble) { if changing { try await h.rename(n) } else { try await h.take(n) }; await moment() } catch { busy = false; hold(0); no(error, n); on = true }
        }
    }
    private func bring() {
        guard whole, !busy else { return }
        busy = true; on = false; say(""); hold(0.8)
        Task { do throws(Handles.Trouble) { try await h.bring(code); back = true; await moment() } catch { busy = false; hold(0); Feel.no(); noes += 1; say(Self.why(error, ""), bad: true); on = true } }
    }
    /// It was on this iPhone before, and the keychain still knows it.
    private func welcome() async { guard how == .choose, h.me == nil, h.code != nil else { return }; await h.refresh(); if h.me != nil, part == .name, !busy { on = false; back = true; await moment() } }

    /// The wave. Everything lights up from the middle, and your number counts up to where you are.
    private func moment() async {
        guard let me = h.me else { return }
        name = me.name; light = .free; sky.speed = 2.4; sky.hurry = 0.22
        withAnimation(Motion.slow) { part = .mine }
        sky.goal = seat(0); sky.ring(2.4); Feel.burst(); AccessibilityNotification.Announcement("@\(me.name) is yours. Number \(me.no)").post()
        try? await Task.sleep(for: .milliseconds(Motion.calm ? 50 : 620)); withAnimation(.smooth(duration: Motion.calm ? 0.2 : 1.1)) { counted = me.no }
        try? await Task.sleep(for: .milliseconds(420)); if !Motion.calm { sky.ring(1.1) }
        busy = false; try? await Task.sleep(for: .seconds(1.6)); sky.hurry = 0; sky.speed = 3.2
    }

    /// Where the galaxy is. While you type it lies above the letters, and afterwards it has the screen to itself.
    private func seat(_ hold: Double) -> Seat {
        var s = stage.seats.home; let size = stage.size, wide = size.width > size.height * 1.15
        switch part {
        case .name, .code:
            s.spot = CGPoint(x: size.width / 2, y: size.height * (wide ? 0.30 : 0.135)); s.zoom *= wide ? 1.2 : 0.92; s.above = 0.42
            s.words = CGRect(x: 0, y: size.height * (wide ? 0.2 : 0.18), width: size.width, height: size.height * 0.5); s.calm = 0.88
            // On a small iPhone the words start higher, so its bright middle goes up and holds back.
            if !wide, size.height < 700 { s.spot.y = size.height * 0.035; s.gas *= 0.6; s.stars *= 0.75; s.words = CGRect(x: 0, y: size.height * 0.10, width: size.width, height: size.height * 0.5) }
            s.far *= 1 - 0.42 * hold; s.zoom *= 1 + 0.55 * hold; s.above += 0.12 * hold; s.roll -= 0.10 * hold
        case .mine: s.spot = CGPoint(x: size.width / 2, y: size.height * (wide ? 0.30 : 0.25)); s.zoom *= 1.16; s.above = 0.58; s.words = CGRect(x: 0, y: size.height * 0.40, width: size.width, height: size.height * 0.34); s.calm = wide ? 0.88 : 0.72
        case .secret: s.spot = CGPoint(x: size.width / 2, y: size.height * 0.10); s.zoom *= 0.9; s.gas *= 0.55; s.stars *= 0.6; s.words = CGRect(x: 0, y: size.height * 0.22, width: size.width, height: size.height * 0.7); s.calm = 0.94
        }
        return s
    }
}

/// The recovery code in four parts, large enough to write down.
struct CodeWords: View {
    let code: String
    var body: some View {
        let p = code.split(separator: "-").map(String.init)
        VStack(spacing: 8) { ForEach(0..<2, id: \.self) { r in HStack(spacing: 22) { ForEach(0..<2, id: \.self) { c in if p.indices.contains(r * 2 + c) { Text(p[r * 2 + c]).inter(30, 560).monospacedDigit().tracking(2) } } } } }
            .lineLimit(1).minimumScaleFactor(0.5).dynamicTypeSize(...DynamicTypeSize.xxLarge).textSelection(.enabled)
            .accessibilityElement().accessibilityLabel("Recovery code").accessibilityValue(code.map { String($0) }.joined(separator: " "))
    }
    /// Only for this iPhone, and gone from the clipboard after ten minutes.
    static func copy(_ c: String) { UIPasteboard.general.setItems([[UTType.plainText.identifier: c]], options: [.localOnly: true, .expirationDate: Date.now.addingTimeInterval(600)]) }
}

/// The same rules as on aphelionbrowser.com/terms, in short.
struct HandleRules: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Head("Rules").padding(.horizontal, -26)
                one("Who can have one", "You have to be 16 or older. An @handle is free and belongs to one person.")
                one("Everyone can see it", "Your name has a page at aphelionbrowser.com. Don’t choose a name that tells strangers more about you than you want.")
                one("Not allowed", "Hate and threats. Rude or sexual words. Names that pretend to be someone else, a company or Aphelion. Private details about people. Anything against the law.")
                one("What happens then", "Some words are stopped by a list. After that a person looks at names that were reported, and removes those that break the rules. You then see the reason in Settings.")
                one("If you think we’re wrong", "Write to hello@aphelionbrowser.com within six months. A person looks at it once more. You can also take it to a court.")
                one("Who we are", "[the maker's name] in Sweden makes Aphelion.")
                Link(destination: URL(string: "https://aphelionbrowser.com/terms")!) { Text("All of it on the web").inter(17, 510).frame(minHeight: 52, alignment: .leading) }.buttonStyle(Quiet()).padding(.bottom, 40)
            }.padding(.horizontal, 26).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }.scrollIndicators(.hidden)
    }
    private func one(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 4) { Text(a).inter(20, 590); Text(b).inter(17, 400, Look.dim).tint(Look.mid).lineSpacing(4) }.padding(.vertical, 14) }
}
#endif
