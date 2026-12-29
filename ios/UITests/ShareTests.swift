import XCTest

/// "Open in Aphelion" in the share menu of another app, here Safari.
final class ShareTests: XCTestCase {
    @MainActor func testALinkComesOver() throws {
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari"), app = XCUIApplication()
        app.launchArguments = ["-aphelion.skip", "YES"]; app.launch(); app.terminate()
        XCUIDevice.shared.system.open(URL(string: "https://example.com/")!)
        XCTAssert(safari.wait(for: .runningForeground, timeout: 10))
        let page = safari.buttons["Page Menu"]; XCTAssert(page.waitForExistence(timeout: 12)); sleep(2); page.tap(); let share = safari.descendants(matching: .any).matching(NSPredicate(format: "label == 'Share'")).firstMatch; XCTAssert(share.waitForExistence(timeout: 6)); share.tap()
        let more = safari.descendants(matching: .any)["View More"].firstMatch; XCTAssert(more.waitForExistence(timeout: 8)); sleep(1); more.tap()
        let ours = safari.descendants(matching: .any)["Open in Aphelion"].firstMatch
        XCTAssert(ours.waitForExistence(timeout: 6))
        for _ in 0..<4 where !ours.isHittable { safari.swipeUp() }
        if let f = ProcessInfo.processInfo.environment["SHOTS"] { try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(filePath: f).appending(path: "share.png")) }
        ours.tap()
        XCTAssert(app.wait(for: .runningForeground, timeout: 10))
        XCTAssert(app.webViews.firstMatch.staticTexts.firstMatch.waitForExistence(timeout: 15))
    }
}
