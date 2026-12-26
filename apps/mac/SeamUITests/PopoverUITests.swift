// SPDX-License-Identifier: AGPL-3.0-only
import XCTest

/// The menu bar popover with real keys, clicks and banners, in the debug build's demo (every name
/// is invented; nothing touches a phone or the installed Seam). These take over the keyboard and
/// mouse, so they run only when asked: `scripts/mac-ui-test.sh`.
final class PopoverUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchEnvironment = ["SEAM_DEMO": "online", "SEAM_DEMO_POPOVER": "items", "SEAM_DEMO_UITEST": "1"]
    }

    override func tearDown() {
        app.terminate()
    }

    /// Clicks Seam Debug's own menu bar item; the popover's search field has the keyboard at once.
    private func openPopover() -> XCUIElement {
        app.launch()
        let item = app.menuBars.statusItems.firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 10), "Seam Debug's menu bar item")
        item.click()
        let search = app.textFields["Search or message someone"]
        XCTAssertTrue(search.waitForExistence(timeout: 5), "the popover opened")
        // Never type unless Seam's own field has the keyboard: keys must not reach another app
        // The popover takes the keyboard without its app counting as frontmost: XCTest brings it forward before typing
        app.activate()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 5), "Seam Debug is frontmost")
        XCTAssertTrue(search.value(forKey: "hasKeyboardFocus") as? Bool == true, "the search has the keyboard")
        return search
    }

    /// A picture of Seam's popover window only (never the rest of the screen), kept with the results,
    /// and a timed step in the log.
    private func snap(_ step: String) {
        let started = Date()
        let window = app.windows.firstMatch
        if window.exists {
            let shot = XCTAttachment(screenshot: window.screenshot())
            shot.name = step
            shot.lifetime = .keepAlways
            add(shot)
        }
        print("SEAM_UI_STEP \(name) \(step) at \(Int(started.timeIntervalSince1970 * 1000))")
    }

    private func row(_ title: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", title)).firstMatch
    }

    private var messagesWindow: XCUIElement {
        app.windows.matching(NSPredicate(format: "title == 'Messages'")).firstMatch
    }

    func testTypingSearchesAndReturnOpensTheConversation() {
        let search = openPopover()
        app.typeText("Jo")
        snap("typed Jo")
        XCTAssertEqual(search.value as? String, "Jo")
        XCTAssertTrue(row("Jo Lee").waitForExistence(timeout: 2))
        XCTAssertFalse(row("Sam Carter").exists, "filtered out")
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(messagesWindow.waitForExistence(timeout: 5), "Return opened Jo Lee's conversation")
        XCTAssertFalse(search.exists, "the popover closed")
    }

    func testDownDownTabRepliesInline() {
        _ = openPopover()
        app.typeKey(.downArrow, modifierFlags: [])
        app.typeKey(.downArrow, modifierFlags: [])
        snap("down down")
        XCTAssertTrue(row("Sam Carter").isSelected, "↓ ↓ selects the second row")
        app.typeKey(.tab, modifierFlags: [])
        let reply = app.textFields["Reply to Sam Carter"]
        XCTAssertTrue(reply.waitForExistence(timeout: 2), "Tab unfolds the reply field")
        app.typeText("On my way")
        snap("reply typed")
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["✓ Sent"].waitForExistence(timeout: 2), "it confirms in place")
        XCTAssertTrue(row("Sam Carter").waitForNonExistence(timeout: 3), "then the row leaves")
    }

    func testRightClickClearThenCommandZBringsItBack() {
        _ = openPopover()
        let bank = row("You spent")
        XCTAssertTrue(bank.waitForExistence(timeout: 2))
        bank.rightClick()
        app.menuItems["Clear"].click()
        XCTAssertTrue(bank.waitForNonExistence(timeout: 3), "cleared from the list")
        snap("cleared")
        app.typeKey("z", modifierFlags: .command)
        XCTAssertTrue(row("You spent").waitForExistence(timeout: 3), "⌘Z brings it back")
        snap("undone")
    }

    func testEscapeStepsBackThenCloses() {
        let search = openPopover()
        app.typeText("Jo")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertEqual(search.value as? String ?? "", "", "the first Escape clears the search")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(search.waitForNonExistence(timeout: 3), "the next closes the popover")
    }

    /// Needs notifications allowed for Seam Debug (System Settings → Notifications) before the run.
    func testABannerClickOpensItsConversation() {
        app.launchEnvironment["SEAM_DEMO_BANNER"] = "1"
        app.launch()
        let centre = XCUIApplication(bundleIdentifier: "com.apple.notificationcenterui")
        let banner = centre.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Look who learned to swim'")).firstMatch
        XCTAssertTrue(banner.waitForExistence(timeout: 10), "the phone's banner showed")
        banner.click()
        XCTAssertTrue(messagesWindow.waitForExistence(timeout: 5), "the click opened Jo Lee's conversation")
    }
}
