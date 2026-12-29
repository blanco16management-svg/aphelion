import SwiftUI

/// The colors of the galaxy as five small lights, and their name.
struct Tones: View {
    let browser: Browser
    var body: some View {
        let now = browser.prefs.tone
        VStack(spacing: 6) {
            Text(now.name).inter(20, 590).contentTransition(.opacity).id(now).transition(.blurReplace)
            HStack(spacing: 6) {
                ForEach(Tone.allCases) { t in
                    Button { browser.color(t) } label: {
                        Circle().fill(RadialGradient(colors: [t.light(0), t.light(1), t.light(1).opacity(0.5)], center: .center, startRadius: 1, endRadius: 13)).frame(width: 24, height: 24)
                            .padding(5).overlay { Circle().strokeBorder(Look.text, lineWidth: 1.6).opacity(t == now ? 1 : 0).scaleEffect(t == now ? 1 : 0.7) }.frame(width: 44, height: 44).contentShape(.circle)
                    }.buttonStyle(Quiet()).accessibilityLabel(t.name).accessibilityAddTraits(t == now ? .isSelected : [])
                }
            }
        }.animation(Motion.quick, value: now)
    }
}
extension Tone {
    func light(_ n: Int) -> Color { let c = inks[n]; return Color(red: Double(c.x), green: Double(c.y), blue: Double(c.z)) }
    /// The next one, or the one before.
    func next(_ n: Int) -> Tone? { let a = Self.allCases, i = a.firstIndex(of: self)! + n; return a.indices.contains(i) ? a[i] : nil }
}

/// Sideways over the galaxy: the next colors. It turns along with your finger.
struct Paint: ViewModifier {
    let browser: Browser, galaxy: Galaxy
    /// How far this lies from the corner of the screen, which is where the galaxy measures from.
    var top: CGFloat = 0, left: CGFloat = 0
    @State private var from: CGFloat = 0
    func body(content: Content) -> some View {
        content.gesture(DragGesture(minimumDistance: 6, coordinateSpace: .local).onChanged { v in
            galaxy.touch(CGPoint(x: v.location.x + left, y: v.location.y + top))
            // Every bit of the way there is a new one, so you can run through all of them in one swipe.
            let far = v.translation.width - from; if abs(far) > 74, let t = browser.prefs.tone.next(far < 0 ? 1 : -1) { from = v.translation.width; browser.color(t) }
        }.onEnded { _ in from = 0; galaxy.release() })
    }
}

/// The icons side by side. The one you have is as bright as it is, with its name below.
struct Icons: View {
    let browser: Browser
    var side: CGFloat = 62
    var body: some View {
        let w = Wardrobe.shared, t = browser.prefs.tone
        Flow(space: 4, line: 14) {
            ForEach(AppIcon.shown(worn: w.worn)) { f in
                let on = w.worn == f
                Button { Feel.touch(0.6); withAnimation(Motion.quick) { w.wear(f, t) } } label: {
                    AppIcon.Tile(face: f, tone: t, on: on, side: side, name: f.name)
                }.buttonStyle(Quiet()).accessibilityLabel(f.name).accessibilityAddTraits(on ? .isSelected : [])
            }
        }.animation(Motion.quick, value: t)
    }
}

/// Settings, how it looks: swipe through the colors of the galaxy, and choose the app's icon.
struct LookPanel: View {
    let browser: Browser
    @State private var galaxy = Galaxy()
    private let sparks = Sparks()
    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                ZStack(alignment: .top) {
                    GeometryReader { g in
                        SpaceView(galaxy: galaxy, sparks: sparks, running: true) {}
                            .onChange(of: g.size, initial: true) { var s = Seats(size: CGSize(width: g.size.width, height: g.size.width * 2), top: 0, bottom: 0).home; s.spot = CGPoint(x: g.size.width / 2, y: g.size.height * 0.54); s.words = .zero; s.calm = 0; galaxy.goal = s }
                    }
                    .mask { LinearGradient(stops: [.init(color: .black, location: 0.72), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom) }
                    .contentShape(.rect).modifier(Paint(browser: browser, galaxy: galaxy)).accessibilityHidden(true)
                    Head("Look")
                }.frame(height: 370)
                Tones(browser: browser)
                Text("App icon").inter(20, 590).padding(.top, 38).padding(.bottom, 18).accessibilityAddTraits(.isHeader)
                Icons(browser: browser).padding(.horizontal, 12)
                if AppIcon.shown(worn: Wardrobe.shared.worn).contains(where: { !AppIcon.always.contains($0) }) { Text("Some icons are only here for a part of the year.").inter(15, 400, Look.dim).padding(.top, 22) }
            }.padding(.bottom, 40).frame(maxWidth: Look.column).frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden).modifier(Pulls()).background(Look.bg)
        .onDisappear { Wardrobe.shared.follow(browser.prefs.tone); if !browser.current.atHome { Tilt.shared.stop() } }
    }
}
extension AppIcon {
    static let always: Set<AppIcon> = [.logo, .galaxy, .light, .eclipse, .nebula, .chrome]
    struct Tile: View {
        let face: AppIcon, tone: Tone, on: Bool, side: CGFloat, name: String
        var body: some View {
            VStack(spacing: 7) {
                Image(face.picture(tone)).resizable().frame(width: side, height: side).id(face.picture(tone)).transition(.opacity).clipShape(.rect(cornerRadius: side * 0.225, style: .continuous)).overlay { RoundedRectangle(cornerRadius: side * 0.225, style: .continuous).strokeBorder(.white.opacity(0.09), lineWidth: 0.7) }
                    .padding(3.5).overlay { RoundedRectangle(cornerRadius: side * 0.225 + 3.5, style: .continuous).strokeBorder(Look.text, lineWidth: 1.8).opacity(on ? 1 : 0).scaleEffect(on ? 1 : 0.94) }
                Text(name).inter(13, on ? 560 : 400, on ? Look.text : Look.dim).lineLimit(1).minimumScaleFactor(0.8)
            }.frame(width: side + 18).contentShape(.rect)
        }
    }
}
