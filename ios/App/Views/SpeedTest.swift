import SwiftUI

/// The speed test: the galaxy turns as fast as your connection is.
struct SpeedTest: View {
    let browser: Browser, stage: Stage
    @State private var sky = Galaxy()
    @State private var sparks = Sparks()
    @State private var list = false
    private var m: Meter { browser.meter }
    /// Then it runs in there, and this page is only for the details.
    private var island: Bool { Island.place(stage.size, stage.safe.top) != nil }

    var body: some View {
        let s = stage.size, wide = s.width > s.height * 1.15, w = wide ? min(420, s.width * 0.44) : min(Look.column, s.width - 52)
        ZStack(alignment: .topLeading) {
            Look.bg
            SpaceView(galaxy: sky, sparks: sparks, running: stage.awake) {}.accessibilityHidden(true)
            VStack(spacing: 0) {
                if !wide { Spacer().frame(height: s.height * 0.525) } else { Spacer(minLength: 0) }
                words.frame(maxWidth: .infinity, minHeight: 236, alignment: .top)
                Spacer(minLength: 0)
                Button(m.running ? "Stop" : m.phase == .ready ? "Start" : "Test again") { Feel.touch(); if m.running { m.stop() } else { m.start(); if island { browser.speed(start: true) } } }.buttonStyle(MainButton())
                Button("Earlier tests") { Feel.touch(0.4); list = true }.buttonStyle(Quiet(50)).inter(17, 400, Look.dim)
                    .opacity(m.past.isEmpty || m.running ? 0 : 1).disabled(m.past.isEmpty || m.running).accessibilityHidden(m.past.isEmpty || m.running)
            }
            .frame(width: w).padding(.top, wide ? stage.safe.top + 20 : 0).padding(.bottom, max(stage.safe.bottom, 12) + 4)
            .frame(width: s.width, height: s.height, alignment: wide ? .trailing : .center).offset(x: wide ? -max(stage.safe.trailing, 28) : 0)
            .animation(Motion.move, value: m.phase)
            Button { Feel.touch(0.4); if m.running, island { browser.speed(start: true) } else { withAnimation(Motion.move) { browser.speeding = false } } } label: { Icon("x").foregroundStyle(Look.mid).frame(width: 60, height: 60).contentShape(.rect) }
                .buttonStyle(Quiet()).accessibilityLabel("Close").frame(width: s.width, alignment: .trailing).padding(.top, stage.safe.top)
        }
        .frame(width: s.width, height: s.height)
        .onAppear { sky.goal = stage.seats.home; sky.settle(); turn() }
        .onDisappear { if !browser.probing { m.stop() } }
        .onChange(of: s) { sky.goal = stage.seats.home }
        .onChange(of: m.now) { turn() }
        .onChange(of: m.phase) { sky.ring(m.phase == .done ? 1 : 0.7); if m.phase == .done { Feel.done() } else if case .failed = m.phase { Feel.no() }; turn() }
        .sheet(isPresented: $list) { EarlierTests(meter: m).presentationBackground(Look.card).preferredColorScheme(.dark).dynamicTypeSize(...DynamicTypeSize.accessibility1) }
    }
    /// Afterwards it calms down, but a fast connection still turns it faster than a slow one.
    private func turn() { sky.hurry = Galaxy.hurry(m.now) * (m.phase == .done ? 0.4 : 1) }

    @ViewBuilder private var words: some View {
        switch m.phase {
        case .ready:
            VStack(spacing: 12) {
                Text("Speed test").inter(38, 590).accessibilityAddTraits(.isHeader)
                Text("Gets and sends test files at Cloudflare for a few seconds. They see your IP address, and nothing else about you.").inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
                if let p = m.past.first { Text("Last time \(Speed.number(p.down)) Mbps").inter(17, 400, Look.mid).padding(.top, 8) }
            }.transition(.opacity)
        case .failed(let why):
            VStack(spacing: 12) {
                Text("The test didn’t work").inter(30, 590).multilineTextAlignment(.center).accessibilityAddTraits(.isHeader)
                Text(why).inter(17, 400, Look.dim).multilineTextAlignment(.center).lineSpacing(5)
            }.transition(.opacity)
        default:
            VStack(spacing: 0) {
                Text(m.phase == .delay ? "0" : Speed.number(m.now)).inter(88, 590).monospacedDigit().lineLimit(1).minimumScaleFactor(0.5).opacity(m.phase == .delay ? 0.25 : 1)
                Text(m.phase == .up ? "Mbps upload" : "Mbps download").inter(17, 400, Look.dim).contentTransition(.opacity)
                HStack(spacing: 34) {
                    if let l = m.last { small("Upload", Speed.number(l.up)) } else if m.phase == .up, let d = m.down { small("Download", Speed.number(d)) }
                    if let d = m.delay { small("Delay", "\(Int(d.rounded())) ms") }
                }.frame(minHeight: 30).padding(.top, 20)
                Text(m.last?.words ?? " ").inter(17, 400, Look.mid).multilineTextAlignment(.center).lineSpacing(5).padding(.top, 14)
            }
            .dynamicTypeSize(...DynamicTypeSize.xxLarge).accessibilityElement(children: .combine).transition(.opacity)
        }
    }
    private func small(_ name: String, _ value: String) -> some View { HStack(spacing: 8) { Text(name).inter(17, 400, Look.dim); Text(value).inter(17, 560).monospacedDigit() }.transition(.opacity) }
}

/// Your tests from before. Only on this iPhone.
struct EarlierTests: View {
    let meter: Meter
    @State private var sure = false
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        VStack(spacing: 0) {
            Head("Earlier tests")
            List {
                ForEach(meter.past) { s in
                    HStack(spacing: 14) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text("\(Speed.number(s.down)) Mbps").inter(17, 510).monospacedDigit()
                            Text("Upload \(Speed.number(s.up)), delay \(Int(s.delay.rounded())) ms").inter(15, 400, Look.dim).monospacedDigit()
                        }
                        Spacer(minLength: 0)
                        VStack(alignment: .trailing, spacing: 1) { Text(s.date.formatted(.dateTime.day().month(.abbreviated).hour().minute())).inter(15, 400, Look.mid); Text(s.mobile ? "Mobile data" : "Wi-Fi").inter(15, 400, Look.dim) }
                    }
                    .frame(minHeight: 60).accessibilityElement(children: .combine)
                    .swipeActions { Button("Remove", role: .destructive) { withAnimation { meter.remove(s) }; if meter.past.isEmpty { dismiss() } } }
                }.listRowSeparator(.hidden).listRowBackground(Color.clear).listRowInsets(EdgeInsets(top: 0, leading: 26, bottom: 0, trailing: 26))
            }.listStyle(.plain).scrollContentBackground(.hidden)
            Button("Delete all") { sure = true }.buttonStyle(Quiet(54)).inter(17, 400, Look.dim)
                .confirmationDialog("Delete all earlier tests?", isPresented: $sure, titleVisibility: .visible) { Button("Delete all", role: .destructive) { meter.removeAll(); dismiss() } } message: { Text("This can’t be undone.") }
        }.presentationDetents([.large])
    }
}
