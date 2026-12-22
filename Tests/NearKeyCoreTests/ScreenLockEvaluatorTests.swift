import XCTest
@testable import NearKeyCore

final class ScreenLockEvaluatorTests: XCTestCase {
    private let uid: UInt32 = 501

    private func session(locked: NSNumber?, onConsole: Bool = true, loginDone: Bool = true, uidValue: UInt32 = 501) -> [String: Any] {
        var dict: [String: Any] = [
            "kCGSSessionUserIDKey": NSNumber(value: uidValue),
            "kCGSSessionOnConsoleKey": NSNumber(value: onConsole),
            "kCGSessionLoginDoneKey": NSNumber(value: loginDone),
        ]
        if let locked { dict["CGSSessionScreenIsLocked"] = locked }
        return dict
    }

    func testBothSignalsAgreeLocked() {
        let result = ScreenLockEvaluator.evaluate(
            session: session(locked: NSNumber(value: true)),
            consoleLocked: true,
            userID: uid
        )
        XCTAssertEqual(result, true)
    }

    func testIOConsoleLockedIsUsedWhenLegacyKeyMissing() {
        let result = ScreenLockEvaluator.evaluate(
            session: session(locked: nil),
            consoleLocked: true,
            userID: uid
        )
        XCTAssertEqual(result, true)
    }

    func testConflictIsUnknownNeverAuthorizesInput() {
        let result = ScreenLockEvaluator.evaluate(
            session: session(locked: NSNumber(value: true)),
            consoleLocked: false,
            userID: uid
        )
        XCTAssertNil(result)
    }

    func testWrongUserOrNotOnConsoleOrLoginNotDoneIsUnknown() {
        XCTAssertNil(ScreenLockEvaluator.evaluate(session: session(locked: NSNumber(value: true), uidValue: 502), consoleLocked: true, userID: uid))
        XCTAssertNil(ScreenLockEvaluator.evaluate(session: session(locked: NSNumber(value: true), onConsole: false), consoleLocked: true, userID: uid))
        XCTAssertNil(ScreenLockEvaluator.evaluate(session: session(locked: NSNumber(value: true), loginDone: false), consoleLocked: true, userID: uid))
        XCTAssertNil(ScreenLockEvaluator.evaluate(session: nil, consoleLocked: true, userID: uid))
    }

    func testBothSignalsFalseMeansUnlocked() {
        let result = ScreenLockEvaluator.evaluate(
            session: session(locked: NSNumber(value: false)),
            consoleLocked: false,
            userID: uid
        )
        XCTAssertEqual(result, false)
    }
}
