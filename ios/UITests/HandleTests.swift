import XCTest

/// A name of your own: getting one, changing it, bringing it from a computer, losing it, and what you can do about others.
@MainActor final class HandleTests: XCTestCase {
    private var app: XCUIApplication!, site: Site!
    override func setUp() async throws { continueAfterFailure = false; Names.reset(); site = Site() }
    override func tearDown() async throws { site.stop() }

    private func start(_ args: String..., fresh: Bool = true, skip: Bool = true) {
        app = XCUIApplication(); app.launchArguments = (fresh ? ["-aphelion.fresh", "YES"] : []) + (skip ? ["-aphelion.skip", "YES"] : []) + ["-aphelion.handles", "127.0.0.1:\(Site.port)"] + args; app.launch()
    }
    private func shot(_ n: String) { if let f = ProcessInfo.processInfo.environment["SHOTS"] { try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(filePath: f).appending(path: "\(n).png")) } }
    private func see(_ e: XCUIElement, _ s: TimeInterval = 8, line: UInt = #line) { let ok = e.waitForExistence(timeout: s); if !ok { shot("fail"); print("SCREEN " + app.debugDescription) }; XCTAssertTrue(ok, "not there: \(e)", line: line) }
    private func text(_ s: String) -> XCUIElement { app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", s)).firstMatch }
    private func settle(_ s: Double = 0.7) { Thread.sleep(forTimeInterval: s) }
    private var box: XCUIElement { app.textFields.matching(NSPredicate(format: "label ENDSWITH '@handle'")).firstMatch }
    private func write(_ s: String) { box.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 20) + s) }
    private func hold(_ s: String) { let b = app.buttons[s]; see(b); let end = Date.now + 6; while !b.isEnabled, .now < end { settle(0.2) }; b.press(forDuration: 1.7) }

    func testChooseANameInTheSetup() {
        start("-aphelion.show", "intro6", skip: false); see(app.staticTexts["A name of your own"], 14); settle(1); app.buttons["Choose a name"].tap()
        see(box); settle(1); shot("n1")
        write("abc"); see(text("At least 4")); write("nova"); see(text("@nova is taken")); see(app.buttons["@itsnova"]); shot("n2")
        write("rudename"); see(text("isn’t allowed"))
        write("Maja Å"); see(text("@maja is free")); settle(0.5); shot("n3")
        // Not before you have said how old you are.
        app.buttons["Hold to claim"].press(forDuration: 1.7); XCTAssertFalse(app.staticTexts["It’s yours."].waitForExistence(timeout: 1))
        app.switches["I’m 16 or older"].tap(); settle()
        // And not when you let go too soon.
        app.buttons["Hold to claim"].press(forDuration: 0.4); XCTAssertFalse(app.staticTexts["It’s yours."].waitForExistence(timeout: 1)); shot("n4")
        hold("Hold to claim"); see(app.staticTexts["It’s yours."]); settle(1.4); shot("n5"); see(app.staticTexts["No. 214"])
        app.buttons["Continue"].tap(); see(app.staticTexts["Your recovery code"]); settle(1); shot("n6"); app.buttons["Copy"].tap(); see(app.buttons["Copied"]); app.buttons["Done"].tap()
        // The setup is over, and the name is in Settings.
        see(app.buttons["Menu"]); settle(1.6); shot("n7"); app.buttons["Menu"].tap(); let s = app.buttons["Settings"]; see(s); settle(); s.tap(); see(app.buttons["@handle, @maja"])
    }
    func testKeepChangeAndDelete() {
        start("-aphelion.show", "choose"); see(box, 14); settle(); write("maja"); see(text("@maja is free")); settle(); app.switches["I’m 16 or older"].tap(); hold("Hold to claim"); see(app.staticTexts["It’s yours."]); app.buttons["Continue"].tap(); see(app.buttons["Done"]); app.buttons["Done"].tap(); settle()
        app.terminate(); start("-aphelion.show", "handle", fresh: false); see(app.staticTexts["No. 214"], 14); settle(); shot("p1")
        app.buttons["Change @handle"].tap(); see(text("free for others")); settle(); write("majalis"); see(text("@majalis is free")); shot("p2"); hold("Hold to change"); see(app.staticTexts["It’s yours."]); app.buttons["Done"].tap(); settle()
        app.terminate(); start("-aphelion.show", "handle", fresh: false); see(app.staticTexts["@majalis"], 14); settle()
        app.swipeUp(); app.buttons["Delete @handle"].firstMatch.tap(); see(text("can’t be undone")); settle(); shot("p3"); app.buttons.matching(identifier: "Delete @handle").allElementsBoundByIndex.last!.tap()
        see(app.buttons["Choose a name"]); XCTAssertEqual(Names.all.withLock { $0.people.count }, 1)
    }
    func testBringItFromAComputer() {
        start("-aphelion.show", "bring"); let f = app.textFields["Recovery code"]; see(f, 14); settle(); f.typeText("7k3m9qx2tdwa4hzr5vbx"); app.buttons["Log in"].tap(); see(text("Nobody has this code")); shot("b1")
        f.typeText(XCUIKeyboardKey.delete.rawValue + "n"); XCTAssertEqual((f.value as? String)?.uppercased(), "7K3M9-QX2TD-WA4HZ-R5VBN"); app.buttons["Log in"].tap()
        see(app.staticTexts["Welcome back."]); settle(1.4); shot("b2"); app.buttons["Done"].tap(); settle()
        // The owner takes it away. You read why.
        Names.remove("nova"); app.terminate(); start("-aphelion.show", "handle", fresh: false); see(app.staticTexts["@nova was removed"], 14); see(text("pretends to be")); settle(); shot("b3"); app.buttons["OK"].tap(); see(app.buttons["Choose a name"])
    }
    func testReportAndBlock() {
        start("-aphelion.show", "handle"); let r = app.buttons["Report a name"]; see(r, 14); settle(); r.tap(); let f = app.textFields["The @handle"]; see(f); settle(); f.tap(); f.typeText("@Nova"); app.buttons["Pretends to be someone"].tap(); settle(); shot("r1")
        app.swipeUp(); let send = app.buttons["Send report"]; see(send); settle(); send.tap(); see(text("has arrived")); XCTAssertEqual(Names.reports, ["nova pretend"]); settle(); shot("r2"); app.buttons["Block @nova"].tap(); see(app.buttons["Unblock @nova"]); settle(); shot("r3")
        // Her page isn't even asked for.
        app.terminate(); start("-aphelion.show", "go:aphelionbrowser.com/@Nova", fresh: false); see(app.staticTexts["You blocked @nova"], 14); settle(); shot("r4"); XCTAssertTrue(app.buttons["Unblock @nova"].exists)
    }
    /// Apple's own check: everything you can touch has a name, a kind and enough room.
    private func listen(_ n: String, line: UInt = #line) throws {
        var wrong: [String] = []
        try app.performAccessibilityAudit(for: [.sufficientElementDescription, .trait, .hitRegion, .elementDetection]) { i in wrong.append("\(n): \(i.compactDescription) \(i.element?.debugDescription.prefix(160) ?? "")"); return true }
        wrong.forEach { print("AUDIT " + $0) }; XCTAssertTrue(wrong.isEmpty, wrong.joined(separator: "\n"), line: line)
    }
    func testVoiceOver() throws {
        start("-aphelion.show", "choose"); see(box, 14); settle(); try listen("choose"); write("maja"); see(text("@maja is free")); settle(); try listen("free")
        app.terminate(); start("-aphelion.show", "handle"); see(app.buttons["Report a name"], 14); settle(); try listen("settings"); app.buttons["Report a name"].tap(); see(app.textFields["The @handle"]); settle(); try listen("report")
        app.terminate(); start("-aphelion.show", "report"); see(app.staticTexts["Privacy report"], 14); settle(); try listen("privacy report")
        app.terminate(); start("-aphelion.show", "bring"); see(app.textFields["Recovery code"], 14); settle(); try listen("bring")
    }
    /// The largest text there is, without movement. Nothing you need may fall off the screen.
    func testLargeAndStill() {
        let big = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL", "-aphelion.calm", "YES"]
        start(big[0], big[1], big[2], big[3], "-aphelion.show", "choose"); see(box, 14); settle(); write("maja"); see(text("@maja is free")); settle(); shot("g1"); let age = app.switches["I’m 16 or older"]; XCTAssertTrue(age.isHittable); age.tap(); hold("Hold to claim"); see(app.staticTexts["It’s yours."]); settle(); shot("g2")
        app.buttons["Continue"].tap(); let done = app.buttons["Done"]; see(done); settle(); shot("g3"); XCTAssertTrue(done.isHittable); done.tap(); settle()
        app.terminate(); start(big[0], big[1], big[2], big[3], "-aphelion.show", "handle", fresh: false); see(app.staticTexts["@maja"], 14); settle(); shot("g4")
        app.terminate(); start(big[0], big[1], big[2], big[3], "-aphelion.show", "report", fresh: false); see(app.staticTexts["Privacy report"], 14); settle(); shot("g5")
    }
    /// The same against the real server on this Mac: `node server/test.mjs serve 8933`, and TEST_RUNNER_SERVER=8933 for the tests.
    func testTheRealServer() throws {
        guard let p = ProcessInfo.processInfo.environment["SERVER"] else { throw XCTSkip("no server") }
        let wire = ["-aphelion.handles", "127.0.0.1:\(p)"], a = "calm\(Int.random(in: 10000...99999))", b = "still\(Int.random(in: 10000...99999))"
        app = XCUIApplication(); app.launchArguments = ["-aphelion.fresh", "YES", "-aphelion.skip", "YES", "-aphelion.show", "choose"] + wire; app.launch()
        see(box, 14); settle(); write("hitler88"); see(text("isn’t allowed")); write("aphelion"); XCTAssertFalse(text("@aphelion is free").waitForExistence(timeout: 2)); write(a); see(text("@\(a) is free")); settle(); app.switches["I’m 16 or older"].tap(); hold("Hold to claim"); see(app.staticTexts["It’s yours."]); settle(1); shot("s1")
        app.buttons["Continue"].tap(); see(app.staticTexts["Your recovery code"]); let code = app.descendants(matching: .any)["Recovery code"].firstMatch.value as? String ?? ""; app.buttons["Done"].tap(); settle()
        func again(_ show: String, fresh: Bool = false) { app.terminate(); app.launchArguments = (fresh ? ["-aphelion.fresh", "YES"] : []) + ["-aphelion.skip", "YES", "-aphelion.show", show] + wire; app.launch() }
        again("change"); see(box, 14); settle(); write(b); see(text("@\(b) is free")); hold("Hold to change"); see(app.staticTexts["It’s yours."]); app.buttons["Done"].tap(); settle()
        // Another iPhone, with the code.
        again("bring", fresh: true); let f = app.textFields["Recovery code"]; see(f, 14); settle(); f.typeText(code.filter { !$0.isWhitespace && $0 != "-" }); app.buttons["Log in"].tap(); see(app.staticTexts["Welcome back."]); see(app.staticTexts["@\(b)"]); app.buttons["Done"].tap(); settle()
        again("handle"); see(app.staticTexts["@\(b)"], 14); settle(); shot("s2"); app.swipeUp(); app.buttons["Delete @handle"].firstMatch.tap(); see(text("can’t be undone")); settle(); app.buttons.matching(identifier: "Delete @handle").allElementsBoundByIndex.last!.tap(); see(app.buttons["Choose a name"])
        again("bring", fresh: true); see(f, 14); settle(); f.typeText(code.filter { !$0.isWhitespace && $0 != "-" }); app.buttons["Log in"].tap(); see(text("Nobody has this code"))
    }
}
