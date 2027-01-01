// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import XCTest

/// The main window with real keys and clicks, in the debug build's demo (every name is invented;
/// nothing touches a phone or the installed Seam). They take over the keyboard and mouse, so they
/// run only when asked: `scripts/mac-ui-test.sh`.
final class WindowUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchEnvironment = ["SEAM_DEMO": "online", "SEAM_DEMO_MESSAGES": "normal", "SEAM_DEMO_UITEST": "window"]
    }

    override func tearDown() {
        app.terminate()
    }

    /// The main window, frontmost with the keyboard: keys must never reach another app.
    private func openWindow() -> XCUIElement {
        app.launch()
        let window = app.windows.matching(NSPredicate(format: "title IN {'Messages', 'Notifications', 'Clipboard', 'Files', 'Pair your phone'}")).firstMatch
        XCTAssertTrue(window.waitForExistence(timeout: 10), "the main window opened")
        window.click()
        XCTAssertTrue(app.state == .runningForeground, "Seam Debug is frontmost")
        return window
    }

    private func snap(_ step: String) {
        let window = app.windows.firstMatch
        if window.exists {
            let shot = XCTAttachment(screenshot: window.screenshot())
            shot.name = step
            shot.lifetime = .keepAlways
            add(shot)
        }
        print("SEAM_UI_STEP \(name) \(step) at \(Int(Date().timeIntervalSince1970 * 1000))")
    }

    private func titled(_ title: String) -> XCUIElement {
        app.windows.matching(NSPredicate(format: "title == %@", title)).firstMatch
    }

    private func text(_ words: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "value BEGINSWITH %@ OR label BEGINSWITH %@", words, words)).firstMatch
    }

    /// A row by its first words: some rows read as one element ("Sam Carter, Running 10 min late…").
    private func row(_ title: String) -> XCUIElement {
        app.cells.containing(NSPredicate(format: "value BEGINSWITH %@ OR label BEGINSWITH %@", title, title)).firstMatch
    }

    func testCommandDigitsSwitchTabs() {
        _ = openWindow()
        app.typeKey("2", modifierFlags: .command)
        XCTAssertTrue(titled("Notifications").waitForExistence(timeout: 2), "⌘2")
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(titled("Clipboard").waitForExistence(timeout: 2), "⌘3")
        app.typeKey("4", modifierFlags: .command)
        XCTAssertTrue(titled("Files").waitForExistence(timeout: 2), "⌘4")
        app.typeKey("1", modifierFlags: .command)
        XCTAssertTrue(titled("Messages").waitForExistence(timeout: 2), "⌘1")
        snap("back on Messages")
    }

    /// One window: Settings takes the tab's place, and every way back leads to the tab it came from.
    func testSettingsTakesTheWindowAndGivesItBack() {
        _ = openWindow()
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(titled("Clipboard").waitForExistence(timeout: 2))
        app.typeKey(",", modifierFlags: .command)
        XCTAssertTrue(titled("Settings").waitForExistence(timeout: 2), "⌘, opened Settings")
        let sync = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Sync the clipboard' OR value BEGINSWITH 'Sync the clipboard'")).firstMatch
        XCTAssertTrue(sync.waitForExistence(timeout: 2), "at the tab's own section")
        XCTAssertEqual(app.windows.count, 1, "in the same window")
        XCTAssertFalse(app.radioButtons["Clipboard"].exists, "the tabs are gone: each name shows once")
        snap("settings")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(titled("Clipboard").waitForExistence(timeout: 2), "Escape goes back")
        app.buttons["Settings"].firstMatch.click()
        XCTAssertTrue(titled("Settings").waitForExistence(timeout: 2), "the toolbar's button")
        app.buttons["Close Settings"].firstMatch.click()
        XCTAssertTrue(titled("Clipboard").waitForExistence(timeout: 2), "the same button goes back")
        app.typeKey(",", modifierFlags: .command)
        app.typeKey(",", modifierFlags: .command)
        XCTAssertTrue(titled("Clipboard").waitForExistence(timeout: 2), "⌘, twice")
        app.typeKey(",", modifierFlags: .command)
        app.typeKey("1", modifierFlags: .command)
        XCTAssertTrue(titled("Messages").waitForExistence(timeout: 2), "⌘1 leaves for its tab")
    }

    /// Escape empties the app filter before it leaves Settings.
    func testEscapeClearsTheAppFilterFirst() {
        _ = openWindow()
        app.typeKey("2", modifierFlags: .command)
        app.typeKey(",", modifierFlags: .command)
        let filter = app.textFields["Filter apps"].firstMatch
        XCTAssertTrue(filter.waitForExistence(timeout: 2))
        filter.click()
        app.typeText("sla")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertEqual(filter.value as? String ?? "", "", "the filter is empty")
        XCTAssertTrue(titled("Settings").exists, "and Settings is still there")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(titled("Notifications").waitForExistence(timeout: 2))
    }

    /// Return and Escape refuse the code check, and leaving the page ends it: neither can pair.
    func testTheCodeCheckIsRefusedByKeysAndByLeaving() {
        for leave in ["return", "escape", "settings"] {
            app.launchEnvironment["SEAM_DEMO_PAIRING"] = "check"
            _ = openWindow()
            XCTAssertTrue(text("Pair with Pixel 9?").waitForExistence(timeout: 3))
            snap("code check")
            switch leave {
            case "return": app.typeKey(.return, modifierFlags: [])
            case "escape": app.typeKey(.escape, modifierFlags: [])
            default:
                app.typeKey(",", modifierFlags: .command)
                XCTAssertTrue(titled("Settings").waitForExistence(timeout: 2))
                app.typeKey(.escape, modifierFlags: [])
            }
            XCTAssertTrue(text("Waiting for your phone").waitForExistence(timeout: 3), "\(leave): a new code")
            XCTAssertFalse(text("Pair with Pixel 9?").exists)
            app.terminate()
        }
    }

    /// Pair waits a moment, then sends; nothing can cover or cancel it after that.
    func testPairIsSentOnceItCanBeClicked() {
        app.launchEnvironment["SEAM_DEMO_PAIRING"] = "check"
        _ = openWindow()
        let pair = app.buttons["Pair"].firstMatch
        XCTAssertTrue(pair.waitForExistence(timeout: 3))
        wait(for: [expectation(for: NSPredicate(format: "isEnabled == true"), evaluatedWith: pair)], timeout: 5)
        pair.click()
        app.typeKey(",", modifierFlags: .command)
        XCTAssertTrue(titled("Pair your phone").exists, "Settings doesn't open over it")
        XCTAssertFalse(app.buttons["Cancel"].firstMatch.isEnabled)
        snap("sending")
    }

    func testFindThenEscapeClears() {
        _ = openWindow()
        app.typeKey("f", modifierFlags: .command)
        app.typeText("jo")
        let search = app.textFields["Search conversations"]
        XCTAssertEqual(search.value as? String, "jo", "⌘F gave the search the keyboard")
        XCTAssertFalse(row("Sam Carter").exists, "filtered out")
        snap("searched")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertEqual(search.value as? String ?? "", "", "Escape clears it")
        XCTAssertTrue(row("Sam Carter").waitForExistence(timeout: 2))
    }

    func testArrowKeysMoveThroughTheConversations() {
        _ = openWindow()
        row("Sam Carter").click()
        app.typeKey(.downArrow, modifierFlags: [])
        XCTAssertTrue(row("Jo Lee").isSelected, "↓ selects the next conversation")
        XCTAssertTrue(app.staticTexts["Jo Lee, WhatsApp · replies are text only"].waitForExistence(timeout: 2), "and opens it")
        app.typeKey(.upArrow, modifierFlags: [])
        XCTAssertTrue(row("Sam Carter").isSelected, "↑ goes back")
        snap("arrowed")
    }

    func testTypingInTheListStartsAReply() {
        _ = openWindow()
        row("Mum").click()
        app.typeText("On my way")
        let field = app.descendants(matching: .any).matching(NSPredicate(format: "placeholderValue == 'Text message'")).firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 2))
        XCTAssertEqual(field.value as? String, "On my way", "the words went into the reply")
        snap("typed a reply")
    }

    func testCommandNStartsANewMessage() {
        _ = openWindow()
        app.typeKey("n", modifierFlags: .command)
        XCTAssertTrue(text("To:").waitForExistence(timeout: 2), "New Message opened")
        snap("new message")
    }

    /// Words written to one number never come back in a New Message to another (CodeRabbit, #120).
    func testCancelledNewMessageBodyNeverReachesTheNextRecipient() {
        _ = openWindow()
        app.typeKey("n", modifierFlags: .command)
        let to = app.textFields["To"]
        XCTAssertTrue(to.waitForExistence(timeout: 2), "New Message opened with To: ready")
        app.typeText("07700 900111")
        let body = app.descendants(matching: .any).matching(NSPredicate(format: "placeholderValue == 'Text message'")).firstMatch
        XCTAssertTrue(body.waitForExistence(timeout: 2), "the body field is there")
        body.click()
        app.typeText("the surprise is at 8")
        XCTAssertEqual(body.value as? String, "the surprise is at 8", "the first body really was written")
        snap("written for the first number")
        app.buttons["Cancel"].click()
        app.typeKey("n", modifierFlags: .command)
        XCTAssertTrue(to.waitForExistence(timeout: 2))
        app.typeText("07700 900222")
        XCTAssertTrue((to.value as? String)?.hasPrefix("07700 900222") == true, "To: has the second number, not \(String(describing: to.value))")
        XCTAssertTrue(body.waitForExistence(timeout: 2), "the body field is there for the second number")
        // Empty, or only its placeholder: never a missing value taken as empty
        let value = body.value as? String
        XCTAssertNotNil(value, "the body field reports its value")
        XCTAssertTrue(value == "" || value == body.placeholderValue, "the earlier words aren't there for the new number")
        snap("new recipient, empty body")
    }

    /// Delete asks first, Cancel keeps it, and the conversation then goes.
    func testDeleteAsksThenRemovesAConversation() {
        _ = openWindow()
        row("Jo Lee").click()
        app.typeKey(.delete, modifierFlags: [])
        let ask = app.sheets.firstMatch
        XCTAssertTrue(ask.waitForExistence(timeout: 3), "it asks first")
        snap("asked")
        ask.buttons["Cancel"].click()
        XCTAssertTrue(row("Jo Lee").exists, "Cancel keeps it")
        app.typeKey(.delete, modifierFlags: [])
        XCTAssertTrue(ask.waitForExistence(timeout: 3))
        ask.buttons["Delete"].click()
        XCTAssertTrue(row("Jo Lee").waitForNonExistence(timeout: 3), "gone")
        XCTAssertTrue(row("Sam Carter").exists, "and only that one")
        snap("deleted")
    }

    func testDeleteRemovesANotification() {
        _ = openWindow()
        app.typeKey("2", modifierFlags: .command)
        let review = row("Design review")
        XCTAssertTrue(review.waitForExistence(timeout: 2))
        review.click()
        app.typeKey(.delete, modifierFlags: [])
        XCTAssertTrue(review.waitForNonExistence(timeout: 3), "Delete removed it")
        snap("removed")
    }

    func testCommandCCopiesAClipboardRow() throws {
        // A running Seam would send the test's copy to the real phone
        try XCTSkipIf(!NSRunningApplication.runningApplications(withBundleIdentifier: "com.avetero.seam").isEmpty,
                      "Seam (not Seam Debug) is running: quit it to run this test")
        _ = openWindow()
        // The test borrows the clipboard, then puts back everything that was on it, every type
        let pb = NSPasteboard.general
        let saved = (pb.pasteboardItems ?? []).map { item in
            item.types.reduce(into: [NSPasteboard.PasteboardType: Data]()) { all, type in all[type] = item.data(forType: type) }
        }
        defer {
            pb.clearContents()
            pb.writeObjects(saved.map { types in
                let item = NSPasteboardItem()
                for (type, data) in types { item.setData(data, forType: type) }
                return item
            })
        }
        app.typeKey("3", modifierFlags: .command)
        let meeting = row("Meeting moved to 3pm, room 4B")
        XCTAssertTrue(meeting.waitForExistence(timeout: 2))
        meeting.click()
        app.typeKey("c", modifierFlags: .command)
        XCTAssertEqual(NSPasteboard.general.string(forType: .string), "Meeting moved to 3pm, room 4B", "⌘C copied the row")
        snap("copied")
    }
}
