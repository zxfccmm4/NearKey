import Foundation

/// The three observable presence states of the monitored device.
public enum Presence: String, Equatable, Sendable {
    case unknown
    case near
    case away
}

public enum AwayReason: String, Equatable, Sendable {
    case rssi
    case timeout
    case bluetoothOff
}

public enum ProximityEvent: Equatable, Sendable {
    case becameNear(smoothedRSSI: Int, isReacquisition: Bool)
    case becameAway(reason: AwayReason, smoothedRSSI: Int?)
}

/// Tunables for the proximity state machine.
public struct ProximityConfig: Codable, Equatable, Sendable {
    /// Smoothed RSSI at or above which the device is considered close.
    public var unlockRSSI: Int
    /// Smoothed RSSI below which the away timer starts.
    public var lockRSSI: Int
    /// How long the smoothed RSSI must stay below `lockRSSI` before "away".
    public var lockDelay: TimeInterval
    /// How long without any valid sample before "away (timeout)".
    public var noSignalTimeout: TimeInterval
    /// Number of samples in the rolling average.
    public var smoothingWindow: Int
    /// Consecutive smoothed readings at/above `unlockRSSI` needed to become near.
    public var minimumUnlockSamples: Int

    public init(
        unlockRSSI: Int = -60,
        lockRSSI: Int = -80,
        lockDelay: TimeInterval = 5,
        noSignalTimeout: TimeInterval = 30,
        smoothingWindow: Int = 5,
        minimumUnlockSamples: Int = 4
    ) {
        self.unlockRSSI = unlockRSSI
        self.lockRSSI = lockRSSI
        self.lockDelay = lockDelay
        self.noSignalTimeout = noSignalTimeout
        self.smoothingWindow = smoothingWindow
        self.minimumUnlockSamples = minimumUnlockSamples
    }

    public static let `default` = ProximityConfig()

    /// Empty when this config is safe to use.
    public var validationIssues: [String] {
        var issues: [String] = []
        if !(unlockRSSI < 0 && unlockRSSI > -127) { issues.append("unlockRSSI 必须在 -1…-126 dBm 之间") }
        if !(lockRSSI < 0 && lockRSSI > -127) { issues.append("lockRSSI 必须在 -1…-126 dBm 之间") }
        if !(lockRSSI < unlockRSSI) { issues.append("lockRSSI 必须低于（更负于）unlockRSSI") }
        if lockDelay < 0 { issues.append("lockDelay 不能为负") }
        if noSignalTimeout <= 0 { issues.append("noSignalTimeout 必须大于 0") }
        if smoothingWindow < 1 { issues.append("smoothingWindow 至少为 1") }
        if minimumUnlockSamples < 1 { issues.append("minimumUnlockSamples 至少为 1") }
        if minimumUnlockSamples > smoothingWindow { issues.append("minimumUnlockSamples 不能超过 smoothingWindow") }
        return issues
    }

    public var isValid: Bool { validationIssues.isEmpty }
}

/// A deterministic, clock-injected proximity state machine.
///
/// The type has no timers and no CoreBluetooth dependency so its behaviour can
/// be exercised exactly in unit tests; the app layer feeds it samples and calls
/// `tick(at:)` from a timer.
///
/// Design against BLEUnlock's known failures:
///  - decisions use the *smoothed* reading only (never a single raw sample);
///  - an unlock-neighbourhood reading must persist for `minimumUnlockSamples`
///    consecutive samples before the state becomes `near`;
///  - the window is never cleared on transitions (avoiding bounce);
///  - leaving near requires `lockDelay` of weak readings, or `noSignalTimeout`
///    of silence;
///  - `isReacquisition` tells the caller whether `near` followed a real `away`
///    (and may therefore arm an automatic unlock).
public struct ProximityEngine: Equatable, Sendable {
    public private(set) var config: ProximityConfig
    public private(set) var state: Presence = .unknown
    public private(set) var window: RSSIWindow
    public private(set) var smoothedRSSI: Int? = nil
    public private(set) var lastSampleAt: TimeInterval? = nil
    private var strongSamples: Int = 0
    private var weakSince: TimeInterval? = nil

    public init(config: ProximityConfig = .default) {
        self.config = config
        self.window = RSSIWindow(capacity: config.smoothingWindow)
    }

    /// Replace the configuration. The presence state is preserved; sample
    /// evidence is reset because thresholds or the window size changed.
    public mutating func updateConfig(_ newConfig: ProximityConfig) {
        config = newConfig
        window = RSSIWindow(capacity: newConfig.smoothingWindow)
        smoothedRSSI = nil
        // Keep lastSampleAt: the no-signal timeout is measured from the last
        // real sample, not from the moment a slider moved. Clearing it here
        // would let a live `near` state survive forever if the device stops
        // advertising right after a settings change (found live 2026-12-21).
        strongSamples = 0
        weakSince = nil
    }

    /// Feed one raw RSSI reading. Returns events caused by this reading.
    @discardableResult
    public mutating func ingest(rssi: Int, at time: TimeInterval) -> [ProximityEvent] {
        guard RSSI.isValid(rssi) else { return [] }
        lastSampleAt = time
        smoothedRSSI = window.add(rssi)
        guard let smoothed = smoothedRSSI else { return [] }

        switch state {
        case .near:
            if smoothed <= config.lockRSSI {
                if weakSince == nil { weakSince = time }
                if time - (weakSince ?? time) >= config.lockDelay {
                    state = .away
                    weakSince = nil
                    strongSamples = 0
                    return [.becameAway(reason: .rssi, smoothedRSSI: smoothed)]
                }
            } else {
                weakSince = nil
            }
            return []

        case .unknown, .away:
            if smoothed >= config.unlockRSSI {
                strongSamples += 1
                if strongSamples >= config.minimumUnlockSamples {
                    let wasAway = state == .away
                    state = .near
                    weakSince = nil
                    strongSamples = 0
                    return [.becameNear(smoothedRSSI: smoothed, isReacquisition: wasAway)]
                }
            } else {
                strongSamples = 0
            }
            return []
        }
    }

    /// Call periodically (e.g. every second). Fires the no-signal timeout.
    @discardableResult
    public mutating func tick(at time: TimeInterval) -> [ProximityEvent] {
        if state == .near, let weak = weakSince, time - weak >= config.lockDelay {
            state = .away
            weakSince = nil
            strongSamples = 0
            return [.becameAway(reason: .rssi, smoothedRSSI: smoothedRSSI)]
        }
        guard let last = lastSampleAt, state != .away else { return [] }
        if time - last >= config.noSignalTimeout {
            state = .away
            weakSince = nil
            strongSamples = 0
            return [.becameAway(reason: .timeout, smoothedRSSI: nil)]
        }
        return []
    }

    /// Bluetooth turned off / became unavailable.
    @discardableResult
    public mutating func bluetoothUnavailable() -> [ProximityEvent] {
        let wasNear = state == .near
        window.reset()
        smoothedRSSI = nil
        lastSampleAt = nil
        strongSamples = 0
        weakSince = nil
        state = .away
        return wasNear ? [.becameAway(reason: .bluetoothOff, smoothedRSSI: nil)] : []
    }

    /// Bluetooth came back. Scanning can resume; state stays where it is.
    public mutating func bluetoothAvailable() {
        window.reset()
        smoothedRSSI = nil
        lastSampleAt = nil
        strongSamples = 0
        weakSince = nil
    }

    /// Forget all observations and return to the initial unknown state.
    public mutating func reset() {
        state = .unknown
        window.reset()
        smoothedRSSI = nil
        lastSampleAt = nil
        strongSamples = 0
        weakSince = nil
    }

    /// Re-anchor to a newly selected device without pretending it is present.
    public mutating func selectNewDevice() {
        reset()
    }
}

/// Starting points for common desk setups. These are guesses calibrated for an
/// iPhone in a front pocket at typical desk height; the settings UI lets the
/// user replace both numbers with today's measured RSSI.
public enum DistancePreset: String, CaseIterable, Sendable {
    case near
    case standard
    case far

    public var title: String {
        switch self {
        case .near: return "近 · 约 1 米"
        case .standard: return "中 · 约 3 米（默认）"
        case .far: return "远 · 约 5 米"
        }
    }

    public var unlockRSSI: Int {
        switch self {
        case .near: return -52
        case .standard: return -60
        case .far: return -68
        }
    }

    public var lockRSSI: Int {
        switch self {
        case .near: return -68
        case .standard: return -80
        case .far: return -85
        }
    }

    public func apply(to config: inout ProximityConfig) {
        config.unlockRSSI = unlockRSSI
        config.lockRSSI = lockRSSI
    }
}
