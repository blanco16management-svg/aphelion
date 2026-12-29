import XCTest

/// Uses Aphelion the way a person does. With SHOTS set to a folder, every step leaves a picture there.
@MainActor final class UseTests: XCTestCase {
    private var app: XCUIApplication!, site: Site!
    override func setUp() async throws { continueAfterFailure = false; site = Site() }
    override func tearDown() async throws { XCUIDevice.shared.orientation = .portrait; site.stop() }

    private func start(_ args: String..., fresh: Bool = true, skip: Bool = true) {
        app = XCUIApplication(); app.launchArguments = (fresh ? ["-aphelion.fresh", "YES"] : []) + (skip ? ["-aphelion.skip", "YES"] : []) + args; app.launch()
    }
    private func shot(_ n: String) { if let f = ProcessInfo.processInfo.environment["SHOTS"] { try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(filePath: f).appending(path: "\(n).png")) } }
    private func see(_ e: XCUIElement, _ s: TimeInterval = 8, line: UInt = #line) { let ok = e.waitForExistence(timeout: s); if !ok { shot("fail"); print("SCREEN " + app.debugDescription) }; XCTAssertTrue(ok, "not there: \(e)", line: line) }
    private func gone(_ e: XCUIElement, line: UInt = #line) { let ok = e.waitForNonExistence(timeout: 6); if !ok { shot("fail") }; XCTAssertTrue(ok, "still there: \(e)", line: line) }
    private var field: XCUIElement { app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Address' OR label BEGINSWITH 'Search or type a site'")).firstMatch }
    private var web: XCUIElement { app.webViews.firstMatch }
    private var tabs: XCUIElement { app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'All tabs'")).firstMatch }
    private func go(_ s: String) { field.tap(); let f = app.textFields.firstMatch; if !f.waitForExistence(timeout: 2) { field.tap() }; see(f); f.typeText(s + "\n") }
    /// Typing here hides the simulator's keyboard for a moment. When it comes back it moves the bar, so wait until the button stands still.
    private func cancel() { let b = app.buttons["Cancel"]; _ = app.keyboards.firstMatch.waitForExistence(timeout: 3); var was = CGRect.null; for _ in 0..<12 where b.exists { let f = b.frame; if f == was { break }; was = f; settle(0.3) }; b.tap() }
    /// The bar has become small, with only the name in it. The test also finds buttons you can't see or press, so it goes by the size.
    private func small(line: UInt = #line) { let f = field, end = Date.now + 6; while f.frame.width > 200, .now < end { settle(0.2) }; if f.frame.width > 200 { shot("fail") }; XCTAssertLessThan(f.frame.width, 200, line: line); settle(0.4) }
    private func whole(line: UInt = #line) { let f = field, end = Date.now + 6; while f.frame.width < 200, .now < end { settle(0.2) }; if f.frame.width < 200 { shot("fail") }; XCTAssertGreaterThan(f.frame.width, 200, line: line); settle(0.4) }
    /// Pulls a panel down by its top. On a small iPhone the menu is so high that it scrolls in the middle.
    private func down() { app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.17)).press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.9))) }
    /// In the middle, like a finger.
    private func press(_ e: XCUIElement) { e.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap() }
    private func settle(_ s: Double = 0.7) { Thread.sleep(forTimeInterval: s) }
    /// Opens the menu and presses something in it, once it has stopped rising.
    private func menu(_ what: String, line: UInt = #line) { app.buttons["Menu"].tap(); let b = app.buttons[what]; see(b, line: line); settle(); b.tap() }

    func testIntroduction() {
        start(skip: false); see(app.staticTexts["Welcome to Aphelion"]); settle(); shot("i1"); XCTAssertLessThan(app.buttons["Get started"].frame.height, 90); app.buttons["Get started"].tap()
        see(app.staticTexts["Choose your search engine"]); app.buttons["DuckDuckGo"].tap(); settle(); XCTAssertTrue(app.buttons["DuckDuckGo"].isSelected); shot("i2"); app.buttons["Continue"].tap()
        see(app.staticTexts["Try the bar"])
        // Back keeps what you chose. A swipe goes on.
        app.buttons["Back"].tap(); see(app.staticTexts["Choose your search engine"]); XCTAssertTrue(app.buttons["DuckDuckGo"].isSelected); app.staticTexts["Choose your search engine"].swipeLeft()
        see(app.staticTexts["Try the bar"]); settle(); shot("i3"); app.buttons["Continue"].tap()
        see(app.staticTexts["Block ads and trackers"]); let strict = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Strict'")).firstMatch; strict.tap(); settle(); XCTAssertTrue(strict.isSelected); shot("i4"); app.buttons["Continue"].tap()
        if app.staticTexts["Lock private tabs"].waitForExistence(timeout: 2) { settle(); shot("i5"); app.buttons["Skip"].tap() }
        see(app.staticTexts["Choose your galaxy"]); app.buttons["Green"].tap(); settle(1); XCTAssertTrue(app.buttons["Green"].isSelected); shot("i6"); app.buttons["Continue"].tap()
        see(app.staticTexts["A name of your own"]); settle(1); shot("i7"); XCTAssertLessThan(app.buttons["Choose a name"].frame.height, 90); app.buttons["Not now"].tap(); see(tabs); see(app.buttons["Menu"]); settle(1); shot("i7")
        // What you chose is in Settings.
        menu("Settings"); see(app.buttons["How strict"]); settle(); XCTAssertEqual(app.buttons["How strict"].value as? String, "Strict"); app.buttons["Close"].tap()
        // It doesn't come back.
        app.terminate(); start(fresh: false, skip: false); see(app.buttons["Menu"]); XCTAssertFalse(app.staticTexts["Welcome to Aphelion"].exists)
    }

    func testBrowsing() {
        start(); see(field); field.tap(); see(app.textFields.firstMatch); settle(); shot("b1"); app.textFields.firstMatch.typeText("moon"); settle(); shot("b2")
        cancel(); see(tabs); settle()
        go(Site.home); see(app.staticTexts["Garden notes"]); settle(1.2); shot("b3")
        // Scrolling makes the bar small, a tap brings it back.
        web.swipeUp(); small(); shot("b4"); press(field); whole()
        web.swipeDown(velocity: .fast); web.swipeDown(velocity: .fast); settle(1)
        web.links["Tomatoes"].tap(); see(app.staticTexts["They need sun and patience."]); settle(1); shot("b5")
        app.buttons["Back"].tap(); see(app.staticTexts["What grew this year, and what did not."]); app.buttons["Back"].tap(); see(app.buttons["Spotify"]); settle(); shot("b6")
        // Typing the start of a site you know finishes it.
        field.tap(); app.textFields.firstMatch.typeText("spo"); settle(); shot("b7"); cancel(); settle()
        // A slow page: the ball gathers while you wait.
        go(Site.home + "/slow"); settle(1); shot("b8"); see(app.staticTexts["Finally."]); settle(); shot("b9")
        go("http://localhost:1"); see(app.staticTexts["Can’t open this page"]); settle(); shot("b10"); XCTAssertTrue(app.buttons["Try again"].isHittable)
    }

    /// A short pull does nothing. A long one loads the page again, and then the page is back in its place.
    func testPullToReload() {
        // Where it is once it has stopped moving.
        func still(_ e: XCUIElement) -> CGFloat { var y = e.frame.minY; for _ in 0..<12 { settle(0.6); let n = e.frame.minY; if abs(n - y) < 0.1 { return n }; y = n }; return y }
        start(); see(field); go(Site.home + "/when"); let when = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Opened at'")).firstMatch; see(when)
        // The page lies small behind the bar until it opens.
        for _ in 0..<20 where when.frame.minY > 300 { settle(0.4) }; let was = when.label
        func pull(_ far: Double) { let a = web.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.25)); a.press(forDuration: 0.05, thenDragTo: a.withOffset(CGVector(dx: 0, dy: far)), withVelocity: 500, thenHoldForDuration: 0.3) }
        // WebKit only says where the page really is once it has moved, so the first small pull is the one to compare with.
        pull(70); let place = still(when); XCTAssertEqual(when.label, was); pull(70); XCTAssertEqual(still(when), place, accuracy: 1); XCTAssertEqual(when.label, was)
        pull(330); see(when); XCTAssertEqual(still(when), place, accuracy: 1); XCTAssertNotEqual(when.label, was); shot("pull")
        // And once more, right after it.
        let then = when.label; pull(330); see(when); XCTAssertEqual(still(when), place, accuracy: 1); XCTAssertNotEqual(when.label, then)
    }

    /// All tabs are the same size once they are there. The ones beside the current tab used to stay small and dark.
    private func alike(_ a: String, _ b: String) { let x = app.buttons[a].firstMatch.frame.size, y = app.buttons[b].firstMatch.frame.size; XCTAssertEqual(x.width, y.width, accuracy: 1); XCTAssertEqual(x.height, y.height, accuracy: 1) }
    func testTabs() {
        start(); see(field); go(Site.home); see(web.links["Beans"]); settle(1); web.links["Beans"].tap(); see(app.staticTexts["A new tab."]); settle(1.2)
        XCTAssertEqual(tabs.label, "All tabs, 2 open"); tabs.tap(); see(app.buttons["Done"]); settle(); alike("Garden notes", "Beans"); shot("t1")
        app.buttons["New tab"].tap(); see(app.buttons["Spotify"]); go(Site.home + "/second"); see(app.staticTexts["They need sun and patience."]); settle(1.2)
        // Swiping the bar changes tab, swiping it up shows them all.
        field.swipeRight(); see(app.staticTexts["A new tab."]); settle(); shot("t2")
        field.swipeUp(); see(app.buttons["Done"]); settle(); alike("Beans", "Tomatoes"); shot("t3")
        app.buttons["Close Beans"].tap(); gone(app.buttons["Close Beans"]); settle(); shot("t4")
        app.buttons["Garden notes"].swipeLeft(); gone(app.buttons["Close Garden notes"]); settle()
        app.buttons["Tomatoes"].tap(); see(app.staticTexts["They need sun and patience."]); XCTAssertEqual(tabs.label, "All tabs, 1 open")
        // They are still there next time.
        XCUIDevice.shared.press(.home); settle(1); app.terminate(); start(fresh: false); see(app.staticTexts["They need sun and patience."])
    }

    /// The bar follows your thumb, also when it rested there before. Held longer, you get the menu instead.
    func testTheBar() {
        start("-aphelion.open", "http://\(Site.home)/new http://\(Site.home)/second"); let first = app.staticTexts["A new tab."], second = app.staticTexts["They need sun and patience."]; see(second); see(tabs); settle(1.2)
        func swipe(_ far: Double, after s: Double) { let a = field.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)); a.press(forDuration: s, thenDragTo: a.withOffset(CGVector(dx: far, dy: 0)), withVelocity: 700, thenHoldForDuration: 0.05) }
        swipe(150, after: 0); see(first); gone(second); settle(); swipe(-150, after: 0.3); see(second); gone(first); settle()
        // Not far enough: it goes back.
        swipe(40, after: 0); settle(); XCTAssertTrue(second.exists); XCTAssertFalse(first.exists)
        field.press(forDuration: 1.1); see(app.buttons["Copy link"]); settle(); shot("bar1"); app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.2)).tap(); gone(app.buttons["Copy link"]); settle(); XCTAssertTrue(second.exists)
        // Right after a swipe the page takes your finger.
        swipe(150, after: 0); see(first); swipe(-150, after: 0); see(second); web.swipeUp(); small(); shot("bar2"); press(field); whole()
        // Up to all tabs, and back out of a card.
        field.swipeUp(); see(app.buttons["Done"]); settle(); shot("bar3"); app.buttons["Beans"].tap(); see(first); see(tabs); settle(); shot("bar4"); XCTAssertTrue(field.isHittable)
        tabs.press(forDuration: 1.1); see(app.buttons["New private tab"]); shot("bar5")
    }

    func testMenuAndPanels() {
        start(); see(field); go(Site.home); see(web.links["Seed list"]); XCTAssertFalse(app.staticTexts["Buy seeds now"].exists); settle(1.5); app.buttons["Menu"].tap(); see(app.staticTexts["2 ads and trackers blocked"]); settle(); shot("m1")
        app.buttons["Favorite"].tap(); see(app.staticTexts["Added to favorites"]); shot("m2")
        web.links["Seed list"].tap(); see(app.staticTexts["Downloading"]); menu("Downloads"); see(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'seeds'")).firstMatch); settle(); shot("m3"); app.buttons["Close"].tap(); settle()
        web.links["Reminder"].tap(); see(app.alerts.staticTexts["Water them."]); shot("m4"); app.alerts.buttons["OK"].tap()
        menu("Find"); see(app.keyboards.firstMatch); settle(); shot("m5"); let end = app.buttons.matching(NSPredicate(format: "label IN {'Done', 'Close', 'close', 'xmark', 'Dismiss'}")).firstMatch; if !end.exists { print("SCREEN " + app.debugDescription) }; end.tap(); settle()
        menu("History"); see(app.staticTexts["Today"]); settle(); shot("m6"); app.buttons["Delete history"].tap(); settle(); shot("m7"); app.buttons.matching(identifier: "Delete history").allElementsBoundByIndex.last!.tap(); see(app.staticTexts["Nothing here yet"]); settle(); shot("m8"); app.buttons["Close"].tap()
        settle(); menu("Settings"); see(app.staticTexts["Search engine"]); settle(); shot("m9"); app.swipeUp(); settle(); shot("m10")
    }

    /// The speed test opens from the menu and from the address field, starts, stops and closes.
    func testSpeedTest() {
        start(); see(field); settle(); app.buttons["Menu"].tap(); see(app.buttons["Speed test"]); settle(); app.buttons["Speed test"].tap(); see(app.staticTexts["Speed test"]); settle(1); shot("s1")
        app.buttons["Start"].tap(); see(app.buttons["Stop"]); shot("s2"); let inIsland = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Speed test. '")).firstMatch.exists; app.buttons["Stop"].tap()
        // With an island it has moved there, and stopping closes it. Without one it is still the page.
        if inIsland { gone(app.buttons["Stop"]) } else { see(app.buttons["Start"]); app.buttons["Close"].tap() }; see(tabs); gone(app.buttons["Start"])
        field.tap(); app.textFields.firstMatch.typeText("speed"); let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Speed test'")).firstMatch; see(row); settle(); shot("s3"); row.tap(); see(app.buttons["Start"])
    }

    /// It runs in the island, over the page you are on. A tap shows the details, and it closes when you push it up, press x, or leave it alone.
    func testSpeedTestInTheIsland() {
        start("-aphelion.open", "http://\(Site.home)/", "-aphelion.show", "wait probe348,94"); let test = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Speed test. '")).firstMatch
        // A phone without an island shows the page for it.
        guard test.waitForExistence(timeout: 8) else { see(app.buttons["Close"]); see(app.staticTexts["348"], 14); return }
        see(app.buttons["Stop"]); shot("i1"); let done = app.buttons["Speed test. 348 Mbps download, 94 Mbps upload, 12 ms delay. Good for everything,\nalso with many people at once."]; see(done, 14); XCTAssertTrue(web.exists); shot("i2")
        test.tap(); see(app.staticTexts["348"]); gone(test); settle(); shot("i3"); app.buttons["Close"].tap(); see(tabs)
        start("-aphelion.show", "wait probe348,94"); see(app.buttons["Stop"]); app.buttons["Stop"].tap(); gone(test); see(field)
        start("-aphelion.show", "wait probe348,94"); see(test); settle(1); test.swipeUp(); gone(test); see(field)
        start("-aphelion.show", "wait probe0"); see(app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'The test didn’t work'")).firstMatch); shot("i4"); XCTAssertTrue(test.waitForNonExistence(timeout: 1)); see(field)
    }

    /// A page that can't open says where the problem is, and history can go by itself.
    func testWhereItStopsAndForgetting() {
        start(); see(field); go("http://nothing.invalid"); see(app.staticTexts["Can’t open this page"])
        see(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Your internet works' OR label BEGINSWITH 'Your iPhone has no' OR label BEGINSWITH 'This Wi-Fi' OR label BEGINSWITH 'Your Wi-Fi is on'")).firstMatch, 12); settle(); shot("w1");
        menu("Settings"); let time = app.buttons["Delete history after"]; see(time); settle(); XCTAssertEqual(time.value as? String, "Never"); time.tap(); see(app.buttons["A day"]); settle(); shot("w2"); app.buttons["A day"].tap(); settle(); XCTAssertEqual(time.value as? String, "A day"); shot("w3")
    }

    /// Blocking off for one site: its ads come back. On again: they are gone.
    func testBlockingForOneSite() {
        start(); see(field); go(Site.home); see(web.links["Seed list"]); XCTAssertFalse(app.staticTexts["Buy seeds now"].exists); settle(1.5)
        app.buttons["Menu"].tap(); let s = app.switches.firstMatch; see(s); settle(); s.switches.firstMatch.tap(); see(app.staticTexts["Nothing is blocked here"]); shot("k1"); down(); see(app.staticTexts["Buy seeds now"]); settle()
        app.buttons["Menu"].tap(); see(s); settle(); s.switches.firstMatch.tap(); gone(app.staticTexts["Nothing is blocked here"]); down(); gone(app.staticTexts["Buy seeds now"])
    }

    func testPrivate() {
        start(); see(field); app.buttons["Menu"].tap(); see(app.buttons["New private tab"]); settle(); shot("p1"); app.buttons["New private tab"].tap(); see(app.staticTexts["Private tabs"]); settle(); shot("p2")
        go(Site.home); see(app.staticTexts["What grew this year, and what did not."]); settle(1); shot("p3"); tabs.tap(); see(app.buttons["Tabs"]); settle(); shot("p4")
        app.buttons["Close Garden notes"].tap(); see(app.buttons["Spotify"]); settle(); menu("History"); see(app.staticTexts["Nothing here yet"])
    }

    /// Tor is off until you turn it on, and pages opened with it never reach your own network.
    func testTorSwitch() {
        start(); see(field); app.buttons["Menu"].tap(); see(app.buttons["New private tab"]); settle(); app.buttons["New private tab"].tap(); see(app.staticTexts["Private tabs"]); settle()
        let s = app.switches.matching(NSPredicate(format: "label BEGINSWITH 'Use Tor'")).firstMatch; see(s); XCTAssertEqual(s.value as? String, "0"); s.switches.firstMatch.tap()
        see(app.switches.matching(NSPredicate(format: "label BEGINSWITH 'Use Tor' AND (label CONTAINS 'Connect' OR label CONTAINS 'can’t connect')")).firstMatch); settle(); shot("o1"); XCTAssertEqual(s.value as? String, "1")
        go(Site.home); see(app.staticTexts["Can’t open this page"]); XCTAssertFalse(app.staticTexts["Garden notes"].exists); see(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Tor doesn’t reach your own network.'")).firstMatch); settle(); shot("o2")
        app.buttons["Back"].tap(); see(s); settle(); s.switches.firstMatch.tap(); settle(); if app.buttons["Close them and turn off Tor"].exists { app.buttons["Close them and turn off Tor"].tap() }
        see(app.staticTexts["Private tabs"]); settle(); XCTAssertEqual(s.value as? String, "0"); shot("o3"); go(Site.home); see(app.staticTexts["Garden notes"])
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

    /// What you add to the home screen is there next time, and goes away again.
    func testHomeScreen() {
        start(); see(field); see(app.buttons["YouTube"]); settle(1); let add = app.buttons["Add to the home screen"]; see(add); shot("h1"); add.tap(); see(app.buttons["Countdown"]); settle(); shot("h2"); app.buttons["Countdown"].tap()
        let name = app.textFields.firstMatch; see(name); name.tap(); name.typeText("Trip"); settle(); shot("h3"); app.buttons["Save"].tap()
        let days = app.buttons.matching(NSPredicate(format: "label CONTAINS 'days until' AND label CONTAINS 'Trip'")).firstMatch; see(days); settle(); add.tap(); see(app.buttons["Your numbers"]); settle(); app.buttons["Your numbers"].tap()
        func numbers(_ s: String) -> XCUIElement { app.buttons.matching(NSPredicate(format: "label CONTAINS 'ads and trackers' AND label CONTAINS %@", s)).firstMatch }
        see(numbers("today")); settle(1); shot("h4"); numbers("today").tap(); see(numbers("in the last 7 days")); numbers("in the last 7 days").tap(); see(numbers("since")); settle(); shot("h5"); numbers("since").tap(); see(numbers("today"))
        app.buttons["Discord"].press(forDuration: 1.1); see(app.buttons["Remove"]); settle(); shot("h6"); app.buttons["Remove"].tap(); gone(app.buttons["Discord"])
        XCUIDevice.shared.press(.home); settle(1); app.terminate(); start(fresh: false); see(days); see(numbers("today")); XCTAssertFalse(app.buttons["Discord"].exists)
        days.press(forDuration: 1.1); see(app.buttons["Remove"]); settle(); app.buttons["Remove"].tap(); gone(days)
    }

    /// Larger text and the desktop site stay with the site, and never come out of a private tab.
    func testEverySiteTheWayYouLikeIt() {
        start(); see(field); go(Site.home + "/who"); see(app.staticTexts["A phone"]); settle(1.2); let was = app.staticTexts["A phone"].frame.height
        app.buttons["Menu"].tap(); let larger = app.buttons["Larger text"]; see(larger); settle(); for _ in 0..<3 { larger.tap() }; see(app.buttons["Text size, 150 percent"]); settle(); shot("d1"); XCTAssertGreaterThan(app.staticTexts["A phone"].frame.height, was * 1.3)
        let desktop = app.switches["Desktop site"]; see(desktop); XCTAssertEqual(desktop.value as? String, "0"); desktop.switches.firstMatch.tap(); see(app.staticTexts["A computer"]); settle(1.2); shot("d2")
        // The next page of the same site, and the next time.
        go(Site.home + "/who?b"); see(app.staticTexts["A computer"]); settle(1); XCUIDevice.shared.press(.home); settle(1); app.terminate(); start(fresh: false); see(app.staticTexts["A computer"]); settle(1.5); app.buttons["Menu"].tap(); see(app.buttons["Text size, 150 percent"]); settle()
        app.buttons["Text size, 150 percent"].tap(); see(app.buttons["Text size, 100 percent"]); desktop.switches.firstMatch.tap(); see(app.staticTexts["A phone"])
        settle(1); menu("New private tab"); see(app.staticTexts["Private tabs"]); go(Site.home + "/who"); see(app.staticTexts["A phone"]); settle(1.2); app.buttons["Menu"].tap(); see(desktop); settle(); desktop.switches.firstMatch.tap(); see(app.staticTexts["A computer"])
        settle(1); tabs.tap(); see(app.buttons["Tabs"]); settle(); app.buttons["Close Who"].tap(); settle(1); go(Site.home + "/who?c"); see(app.staticTexts["A phone"])
    }

    func testOnItsSide() {
        start(); see(field); XCUIDevice.shared.orientation = .landscapeLeft; settle(1.5); shot("l1"); go(Site.home); see(app.staticTexts["Garden notes"]); settle(1.2); shot("l2"); app.buttons["Menu"].tap(); see(app.buttons["Settings"]); settle(); shot("l5"); XCTAssertTrue(app.buttons["Settings"].isHittable && app.buttons["Larger text"].isHittable); app.buttons["Settings"].tap(); see(app.staticTexts["Search engine"]); settle(); app.buttons["Close"].tap(); settle(); tabs.tap(); see(app.buttons["Done"]); settle(); shot("l3"); XCUIDevice.shared.orientation = .portrait; settle(1.2); shot("l4")
    }

    /// Turning the phone while something is in full screen: the page keeps the right width, then and afterwards.
    func testTurningInFullScreen() {
        film(); let long = Int(max(app.frame.width, app.frame.height)), short = Int(min(app.frame.width, app.frame.height)); says("Page \(short)")
        for quick in [false, true] {
            app.buttons["Full screen"].tap(); if !quick { says("Full \(short)"); settle(1) }
            XCUIDevice.shared.orientation = .landscapeLeft; settle(2); shot("f1\(quick)"); let full = Int(text.label.split(separator: " ").last!)!; XCTAssertGreaterThan(full, short + 100, "thin in full screen, quick \(quick)")
            text.tap(); settle(2); shot("f2\(quick)"); let page = Int(text.label.split(separator: " ").last!)!; XCTAssertTrue(text.label.hasPrefix("Page")); XCTAssertGreaterThan(page, long - 200, "thin after full screen, quick \(quick)")
            XCUIDevice.shared.orientation = .portrait; settle(1.5); says("Page \(short)"); shot("f3\(quick)")
        }
    }
    /// The other way: opened on its side, closed upright.
    func testTurningBackInFullScreen() {
        film(); let short = Int(min(app.frame.width, app.frame.height)); XCUIDevice.shared.orientation = .landscapeLeft; settle(2); shot("f5"); app.buttons["Full screen"].tap(); settle(2); shot("f6"); XCTAssertTrue(text.label.hasPrefix("Full")); XCUIDevice.shared.orientation = .portrait; settle(2); shot("f7"); says("Full \(short)"); text.tap(); settle(1.5); says("Page \(short)"); shot("f8")
    }
    private var text: XCUIElement { app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Page ' OR label BEGINSWITH 'Full '")).firstMatch }
    private func film() { start(); see(field); go(Site.home + "/film"); see(text); settle(1) }
    private func says(_ s: String, line: UInt = #line) { let ok = expectation(for: NSPredicate(format: "label == %@", s), evaluatedWith: text); let r = XCTWaiter.wait(for: [ok], timeout: 5); if r != .completed { shot("fail") }; XCTAssertEqual(text.label, s, line: line) }

    /// iOS closed the app: the tab still knows the page before, and how far down you were. A private tab is gone.
    func testTabsKeepTheirWay() {
        start(); see(field); go(Site.home); see(app.staticTexts["Garden notes"]); settle(1); web.links["Tomatoes"].tap(); see(app.staticTexts["They need sun and patience."]); settle(1.5)
        web.swipeUp(velocity: .fast); settle(1.5); let low = app.staticTexts["They need sun and patience."]; XCTAssertFalse(low.isHittable); shot("w1"); small(); press(field); whole()
        menu("New private tab"); see(app.staticTexts["Private tabs"]); go(Site.home + "/new"); see(app.staticTexts["A new tab."]); settle(1)
        XCUIDevice.shared.press(.home); settle(2); app.terminate()
        start(fresh: false); see(web); settle(2.5); shot("w2"); XCTAssertFalse(app.staticTexts["A new tab."].exists); XCTAssertTrue(app.staticTexts["Row 1. Red by August."].exists); XCTAssertFalse(low.isHittable)
        web.swipeDown(velocity: .fast); web.swipeDown(velocity: .fast); settle(); app.buttons["Back"].tap(); see(app.staticTexts["What grew this year, and what did not."]); shot("w3")
    }

    /// A download that breaks off stays in the list, and can be tried again.
    func testDownloadAgain() {
        start(); see(field); let p = Site.home + "/half?\(Int.random(in: 0...999999))"; go(p); settle(2.5)
        menu("Downloads"); let row = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Did not finish'")).firstMatch; see(row); XCTAssertTrue(row.label.contains("Try again")); shot("d1"); row.tap()
        let done = app.buttons.matching(NSPredicate(format: "label CONTAINS 'half' AND label CONTAINS 'byte'")).firstMatch; see(done); shot("d2")
    }

    func testPrivacyReport() {
        start("-aphelion.show", "week"); see(field); settle(1.5); menu("Settings"); let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Privacy report'")).firstMatch; see(row); row.tap()
        let all = app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'in the last 7 days'")).firstMatch; see(all); XCTAssertTrue(all.label.filter(\.isNumber).hasPrefix("1384")); settle(); shot("r1")
        app.buttons.matching(NSPredicate(format: "value == '340 blocked'")).firstMatch.tap(); see(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH '340'")).firstMatch); shot("r2")
    }

    /// Off until you turn it on. The iPhone asks, and the switch says the truth, also after a restart.
    func testWeekly() {
        start("-aphelion.show", "report"); let w = app.switches.matching(NSPredicate(format: "label BEGINSWITH 'Tell me once a week'")).firstMatch; see(w); settle(); XCTAssertEqual(w.value as? String, "0"); w.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
        let board = XCUIApplication(bundleIdentifier: "com.apple.springboard"), allow = board.buttons["Allow"]; if allow.waitForExistence(timeout: 4) { allow.tap() }
        settle(1); XCTAssertEqual(w.value as? String, "1"); shot("v1"); app.terminate(); start("-aphelion.show", "report", fresh: false); see(w); settle(); XCTAssertEqual(w.value as? String, "1")
        w.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap(); settle(); XCTAssertEqual(w.value as? String, "0")
    }

    /// What was typed with an @ in the page's part is a page, not a search.
    func testAtSign() { start(); see(field); go(Site.home + "/@name"); see(app.staticTexts["Nothing here"]) }

    /// A link from another app comes before the setup.
    func testALinkBeforeTheSetup() {
        start(skip: false); see(app.staticTexts["Welcome to Aphelion"]); settle(); app.open(URL(string: "http://\(Site.home)/new")!); see(app.staticTexts["A new tab."]); XCTAssertFalse(app.staticTexts["Welcome to Aphelion"].exists); XCTAssertTrue(field.isHittable); shot("l1")
        app.terminate(); start(fresh: false, skip: false); see(app.staticTexts["Welcome to Aphelion"])
    }

    func testLargeText() { start("-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"); see(field); settle(); shot("x1"); app.buttons["Menu"].tap(); settle(); shot("x2") }
}
