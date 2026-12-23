import XCTest

/// Uses Aphelion the way a person does. With SHOTS set to a folder, every step leaves a picture there.
@MainActor final class UseTests: XCTestCase {
    private var app: XCUIApplication!, site: Site!
    override func setUp() async throws { continueAfterFailure = false; site = Site() }
    override func tearDown() async throws { site.stop() }

    private func start(_ args: String..., fresh: Bool = true, skip: Bool = true) {
        app = XCUIApplication(); app.launchArguments = (fresh ? ["-aphelion.fresh", "YES"] : []) + (skip ? ["-aphelion.skip", "YES"] : []) + args; app.launch()
    }
    private func shot(_ n: String) { if let f = ProcessInfo.processInfo.environment["SHOTS"] { try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(filePath: f).appending(path: "\(n).png")) } }
    private func see(_ e: XCUIElement, _ s: TimeInterval = 8, line: UInt = #line) { let ok = e.waitForExistence(timeout: s); if !ok { shot("fail"); print("SCREEN " + app.debugDescription) }; XCTAssertTrue(ok, "not there: \(e)", line: line) }
    private func gone(_ e: XCUIElement, line: UInt = #line) { XCTAssertTrue(e.waitForNonExistence(timeout: 6), "still there: \(e)", line: line) }
    private var field: XCUIElement { app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Address' OR label BEGINSWITH 'Search or type a site'")).firstMatch }
    private var web: XCUIElement { app.webViews.firstMatch }
    private var tabs: XCUIElement { app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'All tabs'")).firstMatch }
    private func go(_ s: String) { field.tap(); let f = app.textFields.firstMatch; see(f); f.typeText(s + "\n") }
    /// Typing here hides the simulator's keyboard for a moment. When it comes back it moves the bar, so wait until the button stands still.
    private func cancel() { let b = app.buttons["Cancel"]; _ = app.keyboards.firstMatch.waitForExistence(timeout: 3); var was = CGRect.null; for _ in 0..<12 where b.exists { let f = b.frame; if f == was { break }; was = f; settle(0.3) }; b.tap() }
    private func settle(_ s: Double = 0.7) { Thread.sleep(forTimeInterval: s) }

    func testIntroduction() {
        start(skip: false); see(app.staticTexts["Welcome to Aphelion"]); settle(); shot("i1"); XCTAssertLessThan(app.buttons["Get started"].frame.height, 90); app.buttons["Get started"].tap()
        see(app.staticTexts["Choose your search engine"]); app.buttons["DuckDuckGo"].tap(); settle(); XCTAssertTrue(app.buttons["DuckDuckGo"].isSelected); shot("i2"); app.buttons["Continue"].tap()
        see(app.staticTexts["Choose your favorites"])
        // Back keeps what you chose. A swipe goes on.
        app.buttons["Back"].tap(); see(app.staticTexts["Choose your search engine"]); XCTAssertTrue(app.buttons["DuckDuckGo"].isSelected); app.staticTexts["Choose your search engine"].swipeLeft()
        see(app.staticTexts["Choose your favorites"]); app.buttons["Wikipedia"].tap(); settle(); shot("i3"); app.buttons["Continue"].tap()
        if app.staticTexts["Lock private tabs"].waitForExistence(timeout: 2) { settle(); shot("i4"); app.buttons["Skip"].tap() }
        see(app.buttons["Start browsing"]); settle(1); shot("i5"); XCTAssertLessThan(app.buttons["Start browsing"].frame.height, 90); app.buttons["Start browsing"].tap(); see(tabs); see(app.buttons["Wikipedia"]); settle(1); shot("i6")
        // It doesn't come back.
        app.terminate(); start(fresh: false, skip: false); see(app.buttons["Wikipedia"]); XCTAssertFalse(app.staticTexts["Welcome to Aphelion"].exists)
    }

    func testBrowsing() {
        start(); see(field); field.tap(); see(app.textFields.firstMatch); settle(); shot("b1"); app.textFields.firstMatch.typeText("moon"); settle(); shot("b2")
        cancel(); see(tabs); settle()
        go(Site.home); see(app.staticTexts["Garden notes"]); settle(1.2); shot("b3")
        // Scrolling makes the bar small, a tap brings it back.
        web.swipeUp(); gone(tabs); settle(0.4); shot("b4"); field.tap(); see(tabs)
        web.swipeDown(velocity: .fast); web.swipeDown(velocity: .fast); settle(1)
        web.links["Tomatoes"].tap(); see(app.staticTexts["They need sun and patience."]); settle(1); shot("b5")
        app.buttons["Back"].tap(); see(app.staticTexts["What grew this year, and what did not."]); app.buttons["Back"].tap(); see(app.buttons["Spotify"]); settle(); shot("b6")
        // Typing the start of a site you know finishes it.
        field.tap(); app.textFields.firstMatch.typeText("spo"); settle(); shot("b7"); cancel(); settle()
        // A slow page: the ball gathers while you wait.
        go(Site.home + "/slow"); settle(1); shot("b8"); see(app.staticTexts["Finally."]); settle(); shot("b9")
        go("http://localhost:1"); see(app.staticTexts["Can’t open this page"]); settle(); shot("b10"); XCTAssertTrue(app.buttons["Try again"].isHittable)
    }

    func testTabs() {
        start(); see(field); go(Site.home); see(web.links["Beans"]); web.links["Beans"].tap(); see(app.staticTexts["A new tab."]); settle(1.2)
        XCTAssertEqual(tabs.label, "All tabs, 2 open"); tabs.tap(); see(app.buttons["Done"]); settle(); shot("t1")
        app.buttons["New tab"].tap(); see(app.buttons["Spotify"]); go(Site.home + "/second"); see(app.staticTexts["They need sun and patience."]); settle(1.2)
        // Swiping the bar changes tab, swiping it up shows them all.
        field.swipeRight(); see(app.staticTexts["A new tab."]); settle(); shot("t2")
        field.swipeUp(); see(app.buttons["Done"]); settle(); shot("t3")
        app.buttons["Close Beans"].tap(); gone(app.buttons["Close Beans"]); settle(); shot("t4")
        app.buttons["Garden notes"].swipeLeft(); gone(app.buttons["Close Garden notes"]); settle()
        app.buttons["Tomatoes"].tap(); see(app.staticTexts["They need sun and patience."]); XCTAssertEqual(tabs.label, "All tabs, 1 open")
        // They are still there next time.
        XCUIDevice.shared.press(.home); settle(1); app.terminate(); start(fresh: false); see(app.staticTexts["They need sun and patience."])
    }

    func testMenuAndPanels() {
        start(); see(field); go(Site.home); see(web.links["Seed list"]); XCTAssertFalse(app.staticTexts["Buy seeds now"].exists); settle(1.5); app.buttons["Menu"].tap(); see(app.staticTexts["2 ads and trackers blocked"]); settle(); shot("m1")
        app.buttons["Favorite"].tap(); see(app.staticTexts["Added to favorites"]); shot("m2")
        web.links["Seed list"].tap(); see(app.staticTexts["Downloading"]); app.buttons["Menu"].tap(); app.buttons["Downloads"].tap(); see(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'seeds'")).firstMatch); settle(); shot("m3"); app.buttons["Close"].tap()
        web.links["Reminder"].tap(); see(app.alerts.staticTexts["Water them."]); shot("m4"); app.alerts.buttons["OK"].tap()
        app.buttons["Menu"].tap(); app.buttons["Find"].tap(); see(app.keyboards.firstMatch); settle(); shot("m5"); let end = app.buttons.matching(NSPredicate(format: "label IN {'Done', 'Close', 'close', 'xmark', 'Dismiss'}")).firstMatch; if !end.exists { print("SCREEN " + app.debugDescription) }; end.tap(); settle()
        app.buttons["Menu"].tap(); app.buttons["History"].tap(); see(app.staticTexts["Today"]); settle(); shot("m6"); app.buttons["Delete history"].tap(); settle(); shot("m7"); app.buttons.matching(identifier: "Delete history").allElementsBoundByIndex.last!.tap(); see(app.staticTexts["Nothing here yet"]); settle(); shot("m8"); app.buttons["Close"].tap()
        settle(); app.buttons["Menu"].tap(); app.buttons["Settings"].tap(); see(app.staticTexts["Search engine"]); settle(); shot("m9"); app.swipeUp(); settle(); shot("m10")
    }

    /// Blocking off for one site: its ads come back. On again: they are gone.
    func testBlockingForOneSite() {
        start(); see(field); go(Site.home); see(web.links["Seed list"]); XCTAssertFalse(app.staticTexts["Buy seeds now"].exists)
        app.buttons["Menu"].tap(); let s = app.switches.firstMatch; see(s); settle(); s.switches.firstMatch.tap(); see(app.staticTexts["Nothing is blocked here"]); shot("k1"); app.swipeDown(velocity: .fast); see(app.staticTexts["Buy seeds now"])
        app.buttons["Menu"].tap(); see(s); settle(); s.switches.firstMatch.tap(); gone(app.staticTexts["Nothing is blocked here"]); app.swipeDown(velocity: .fast); gone(app.staticTexts["Buy seeds now"])
    }

    func testPrivate() {
        start(); see(field); app.buttons["Menu"].tap(); see(app.buttons["New private tab"]); settle(); shot("p1"); app.buttons["New private tab"].tap(); see(app.staticTexts["Private tabs"]); settle(); shot("p2")
        go(Site.home); see(app.staticTexts["What grew this year, and what did not."]); settle(1); shot("p3"); tabs.tap(); see(app.buttons["Tabs"]); settle(); shot("p4")
        app.buttons["Close Garden notes"].tap(); see(app.buttons["Spotify"]); settle(); app.buttons["Menu"].tap(); app.buttons["History"].tap(); see(app.staticTexts["Nothing here yet"])
    }

    /// Private tabs with the lock on: closed from the first moment, also after leaving the app. Nobody can answer Face ID in a test, so what comes after it is checked by hand.
    func testLockedPrivate() throws {
        start("-lock", "YES"); see(field); app.buttons["Menu"].tap(); see(app.buttons["New private tab"]); settle(); app.buttons["New private tab"].tap(); see(app.staticTexts["Private tabs are locked"])
        settle(1.2); shot("n1"); if field.exists || app.staticTexts["Private tabs"].exists { print("SCREEN " + app.debugDescription) }
        XCTAssertFalse(field.exists, "the bar can be reached"); XCTAssertFalse(app.staticTexts["Private tabs"].exists, "the page behind can be read")
        XCUIDevice.shared.press(.home); settle(1); app.activate(); see(app.staticTexts["Private tabs are locked"]); settle(1); shot("n2"); XCTAssertFalse(field.exists)
    }

    /// Search among tabs, put them in a group, and move them around.
    func testTabGroups() {
        start(); see(field); go(Site.home); see(app.staticTexts["Garden notes"]); settle(1); tabs.tap(); see(app.buttons["Done"]); app.buttons["New tab"].tap(); see(app.buttons["Spotify"]); go(Site.home + "/second"); see(app.staticTexts["They need sun and patience."]); settle(1.2)
        tabs.tap(); see(app.buttons["Done"]); settle(); let search = app.textFields.firstMatch, garden = app.buttons["Garden notes"], tomatoes = app.buttons["Tomatoes"]
        search.tap(); search.typeText("tom"); gone(garden); see(tomatoes); settle(); shot("g1"); search.typeText("xx"); see(app.staticTexts["No tabs found"]); app.buttons["Clear"].tap(); see(garden); app.swipeUp(); settle()
        // Hold a tab: a new group with it.
        tomatoes.press(forDuration: 1.1); see(app.buttons["New group with this tab"]); settle(); shot("g2"); app.buttons["New group with this tab"].tap(); let name = app.alerts.textFields.firstMatch; see(name); settle(); name.typeText("Food"); shot("g3"); app.alerts.buttons["Save"].tap()
        let food = app.buttons["Food"]; see(food); settle(); food.tap(); gone(garden); see(tomatoes); settle(); shot("g4"); app.buttons["All"].tap(); see(garden); settle()
        // Pull one tab to where the other one is.
        let was = garden.frame; XCTAssertLessThan(was.minX, tomatoes.frame.minX); garden.press(forDuration: 0.7, thenDragTo: tomatoes, withVelocity: .slow, thenHoldForDuration: 0.6); settle(1.2); shot("g5"); XCTAssertGreaterThan(garden.frame.minX, tomatoes.frame.minX); XCTAssertEqual(tomatoes.frame.minX, was.minX, accuracy: 2)
        // Pull it onto the name of the group.
        garden.press(forDuration: 0.7, thenDragTo: food, withVelocity: .slow, thenHoldForDuration: 0.5); settle(1.2); food.tap(); settle(); see(garden); see(tomatoes); shot("g6")
        app.buttons["Done"].tap(); see(tabs); settle(); XCTAssertEqual(tabs.label, "All tabs, 2 open")
        // Everything is still there next time.
        XCUIDevice.shared.press(.home); settle(1); app.terminate(); start(fresh: false); see(tabs); tabs.tap(); see(food); settle(); XCTAssertTrue(food.isSelected); see(garden)
    }

    func testOnItsSide() {
        start(); see(field); XCUIDevice.shared.orientation = .landscapeLeft; settle(1.5); shot("l1"); go(Site.home); see(app.staticTexts["Garden notes"]); settle(1.2); shot("l2"); tabs.tap(); see(app.buttons["Done"]); settle(); shot("l3"); XCUIDevice.shared.orientation = .portrait; settle(1.2); shot("l4")
    }

    func testLargeText() { start("-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"); see(field); settle(); shot("x1"); app.buttons["Menu"].tap(); settle(); shot("x2") }
}
