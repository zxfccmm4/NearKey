import XCTest
@testable import NearKeyCore

final class RSSIWindowTests: XCTestCase {
    func testRollingWindowAveragesOnlyRetainedSamples() {
        var window = RSSIWindow(capacity: 3)
        XCTAssertEqual(window.add(-50), -50)
        XCTAssertEqual(window.add(-60), -55)
        XCTAssertEqual(window.add(-70), -60)
        XCTAssertTrue(window.isFull)
        // The oldest sample (-50) is dropped: mean(-60, -70, -80) = -70.
        XCTAssertEqual(window.add(-80), -70)
        XCTAssertEqual(window.count, 3)
    }

    func testInvalidReadingsAreIgnored() {
        var window = RSSIWindow(capacity: 3)
        window.add(-60)
        XCTAssertEqual(window.count, 1)
        XCTAssertEqual(window.add(127), -60) // CoreBluetooth "unavailable" sentinel
        XCTAssertEqual(window.add(0), -60)
        XCTAssertEqual(window.add(-127), -60)
        XCTAssertEqual(window.count, 1)
    }

    func testResetClearsWindow() {
        var window = RSSIWindow(capacity: 2)
        window.add(-50)
        window.add(-60)
        window.reset()
        XCTAssertNil(window.mean)
        XCTAssertEqual(window.count, 0)
    }

    func testValidationRejectsSentinels() {
        XCTAssertTrue(RSSI.isValid(-60))
        XCTAssertFalse(RSSI.isValid(127))
        XCTAssertFalse(RSSI.isValid(0))
        XCTAssertFalse(RSSI.isValid(-127))
    }

    func testDistanceEstimateIsDisplayHintOnly() {
        let oneMeter = DistanceEstimate.meters(rssi: -59)
        XCTAssertNotNil(oneMeter)
        XCTAssertEqual(oneMeter ?? 0, 1.0, accuracy: 0.01)
        XCTAssertNil(DistanceEstimate.meters(rssi: 127))
        XCTAssertEqual(DistanceEstimate.describe(rssi: 127), "—")
    }
}
