import XCTest
@testable import NearKeyCore

final class ProximityEngineTests: XCTestCase {
    private func makeConfig(
        unlock: Int = -60,
        lock: Int = -80,
        lockDelay: TimeInterval = 5,
        timeout: TimeInterval = 30,
        window: Int = 5,
        minSamples: Int = 4
    ) -> ProximityConfig {
        ProximityConfig(
            unlockRSSI: unlock,
            lockRSSI: lock,
            lockDelay: lockDelay,
            noSignalTimeout: timeout,
            smoothingWindow: window,
            minimumUnlockSamples: minSamples
        )
    }

    private func assertState(_ actual: Presence, _ expected: Presence, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(actual, expected, file: file, line: line)
    }

    private func assertEvents(_ actual: [ProximityEvent], _ expected: [ProximityEvent], file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(actual, expected, file: file, line: line)
    }

    func testDefaultConfigIsValid() {
        XCTAssertTrue(ProximityConfig.default.isValid)
        XCTAssertEqual(ProximityConfig.default.unlockRSSI, -60)
        XCTAssertEqual(ProximityConfig.default.lockRSSI, -80)
        XCTAssertEqual(ProximityConfig.default.lockDelay, 5)
        XCTAssertEqual(ProximityConfig.default.noSignalTimeout, 30)
        XCTAssertEqual(ProximityConfig.default.smoothingWindow, 5)
        XCTAssertEqual(ProximityConfig.default.minimumUnlockSamples, 4)
    }

    func testInvalidConfigIsReported() {
        var config = ProximityConfig.default
        config.unlockRSSI = -90 // below lock threshold: ordering is invalid
        XCTAssertFalse(config.isValid)
        XCTAssertTrue(config.validationIssues.contains { $0.contains("lockRSSI") })

        config = ProximityConfig.default
        config.minimumUnlockSamples = 99
        XCTAssertFalse(config.isValid)

        config = ProximityConfig.default
        config.lockDelay = -1
        XCTAssertFalse(config.isValid)
    }

    func testSingleStrongSpikeDoesNotBecomeNear() {
        var engine = ProximityEngine(config: makeConfig())
        for i in 0..<5 { engine.ingest(rssi: -90, at: TimeInterval(i)) }
        // One reflection-like spike. Smoothed mean = (-90*4 + -30)/5 = -78, still < -60.
        let events = engine.ingest(rssi: -30, at: 5)
        assertEvents(events, [])
        assertState(engine.state, .unknown)
    }

    func testSustainedStrongSamplesBecomeNear() {
        var engine = ProximityEngine(config: makeConfig())
        var events: [ProximityEvent] = []
        for i in 0..<4 {
            events = engine.ingest(rssi: -50, at: TimeInterval(i))
        }
        assertEvents(events, [.becameNear(smoothedRSSI: -50, isReacquisition: false)])
        assertState(engine.state, .near)
    }

    func testBelowUnlockThresholdNeverBecomesNear() {
        var engine = ProximityEngine(config: makeConfig(unlock: -60, window: 1, minSamples: 1))
        assertEvents(engine.ingest(rssi: -70, at: 0), [])
        assertState(engine.state, .unknown)

        var other = ProximityEngine(config: makeConfig(unlock: -60, window: 1, minSamples: 1))
        assertEvents(other.ingest(rssi: -61, at: 0), [])
        assertState(other.state, .unknown)

        // At the threshold exactly it does become near (>= comparison).
        assertEvents(other.ingest(rssi: -60, at: 1), [.becameNear(smoothedRSSI: -60, isReacquisition: false)])
    }

    func testWeakNeedsLockDelayAndBouncesResetTimer() {
        let config = makeConfig(unlock: -60, lock: -80, lockDelay: 5, window: 1, minSamples: 1)
        var engine = ProximityEngine(config: config)
        engine.ingest(rssi: -50, at: 0)
        assertState(engine.state, .near)

        assertEvents(engine.ingest(rssi: -85, at: 1), [])
        // Bounce back to a reading above the lock threshold cancels the timer.
        assertEvents(engine.ingest(rssi: -70, at: 2), [])
        assertEvents(engine.tick(at: 4), [])
        assertState(engine.state, .near)

        // Now stay weak for the full delay: tick at the boundary fires.
        assertEvents(engine.ingest(rssi: -85, at: 5), [])
        assertEvents(engine.tick(at: 9), [])
        assertEvents(engine.tick(at: 10), [.becameAway(reason: .rssi, smoothedRSSI: -85)])
        assertState(engine.state, .away)
    }

    func testNoSignalTimeoutBecomesAway() {
        let config = makeConfig(timeout: 30, window: 1, minSamples: 1)
        var engine = ProximityEngine(config: config)
        engine.ingest(rssi: -50, at: 100)
        assertState(engine.state, .near)
        assertEvents(engine.tick(at: 129), [])
        assertEvents(engine.tick(at: 130), [.becameAway(reason: .timeout, smoothedRSSI: nil)])
        assertState(engine.state, .away)
    }

    func testReacquisitionIsFlaggedAfterAway() {
        let config = makeConfig(lockDelay: 0, timeout: 30, window: 1, minSamples: 1)
        var engine = ProximityEngine(config: config)
        assertEvents(engine.ingest(rssi: -50, at: 0), [.becameNear(smoothedRSSI: -50, isReacquisition: false)])
        assertEvents(engine.ingest(rssi: -85, at: 1), [.becameAway(reason: .rssi, smoothedRSSI: -85)])
        assertEvents(engine.ingest(rssi: -50, at: 2), [.becameNear(smoothedRSSI: -50, isReacquisition: true)])
    }

    func testInvalidSamplesDoNotChangeState() {
        var engine = ProximityEngine(config: makeConfig(window: 1, minSamples: 1))
        assertEvents(engine.ingest(rssi: 127, at: 0), [])
        assertState(engine.state, .unknown)
        XCTAssertNil(engine.smoothedRSSI)
        XCTAssertNil(engine.lastSampleAt)
    }

    func testBluetoothUnavailableIsSilentFromUnknownButEmitsFromNear() {
        var engine = ProximityEngine(config: makeConfig(window: 1, minSamples: 1))
        assertEvents(engine.bluetoothUnavailable(), [])
        assertState(engine.state, .away)

        engine.bluetoothAvailable()
        _ = engine.ingest(rssi: -50, at: 0)
        assertState(engine.state, .near)
        assertEvents(engine.bluetoothUnavailable(), [.becameAway(reason: .bluetoothOff, smoothedRSSI: nil)])
    }

    func testUpdateConfigResetsEvidenceButKeepsPresence() {
        var engine = ProximityEngine(config: makeConfig(window: 1, minSamples: 1))
        engine.ingest(rssi: -50, at: 0)
        assertState(engine.state, .near)
        var config = engine.config
        config.smoothingWindow = 3
        config.minimumUnlockSamples = 2
        engine.updateConfig(config)
        assertState(engine.state, .near)
        XCTAssertNil(engine.smoothedRSSI)
        XCTAssertEqual(engine.lastSampleAt, 0)
    }

    func testUpdateConfigDoesNotStopNoSignalTimeout() {
        // Regression: after a settings change reset lastSampleAt to nil, a
        // live `near` state with no further samples never timed out and the
        // screen never locked when the user walked away (reported 2026-12-21).
        var engine = ProximityEngine(config: makeConfig(timeout: 30, window: 1, minSamples: 1))
        engine.ingest(rssi: -50, at: 100)
        assertState(engine.state, .near)
        var config = engine.config
        config.unlockRSSI = -52
        config.lockRSSI = -68
        engine.updateConfig(config)
        assertState(engine.state, .near)
        assertEvents(engine.tick(at: 129), [])
        assertEvents(engine.tick(at: 130), [.becameAway(reason: .timeout, smoothedRSSI: nil)])
        assertState(engine.state, .away)
    }
}
