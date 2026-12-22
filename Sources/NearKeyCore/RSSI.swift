import Foundation

/// Validation and smoothing of BLE Received Signal Strength Indicator samples.
public enum RSSI {
    /// CoreBluetooth reports 127 (and sometimes 0) when a reading is unavailable.
    /// A legitimate RSSI is a small negative dBm value.
    public static func isValid(_ value: Int) -> Bool {
        value < 0 && value > -127
    }
}

/// A fixed-size rolling window of RSSI samples.
///
/// The average — not a single raw reading — is what the proximity state machine
/// consumes. A single reflection or an advertisement burst must never be able
/// to flip presence (see BLEUnlock PR #183).
public struct RSSIWindow: Equatable, Sendable {
    public let capacity: Int
    private var samples: [Int] = []
    private var runningTotal: Int = 0

    public init(capacity: Int = 5) {
        self.capacity = max(1, capacity)
    }

    public var count: Int { samples.count }
    public var isFull: Bool { samples.count >= capacity }

    /// Mean of the retained samples, or nil when the window is empty.
    public var mean: Double? {
        guard !samples.isEmpty else { return nil }
        return Double(runningTotal) / Double(samples.count)
    }

    /// Mean rounded to the nearest integer dBm value used for decisions.
    public var roundedMean: Int? {
        mean.map { Int($0.rounded()) }
    }

    /// Adds one sample. Invalid readings (e.g. CoreBluetooth's 127 sentinel)
    /// are ignored and do not enter the window. Returns the new rounded mean.
    @discardableResult
    public mutating func add(_ raw: Int) -> Int? {
        guard RSSI.isValid(raw) else { return roundedMean }
        samples.append(raw)
        runningTotal += raw
        if samples.count > capacity {
            runningTotal -= samples.removeFirst()
        }
        return roundedMean
    }

    public mutating func reset() {
        samples.removeAll(keepingCapacity: true)
        runningTotal = 0
    }
}

/// Rough, display-only distance estimate from RSSI.
///
/// This is deliberately NOT used for lock/unlock decisions: a body, a desk and
/// walls all move the reading by more than a floor's worth of distance. It is
/// only shown in the UI as an order-of-magnitude hint.
public enum DistanceEstimate {
    public static func meters(
        rssi: Int,
        txPowerAtOneMeter: Int = -59,
        pathLossExponent: Double = 2.0
    ) -> Double? {
        guard RSSI.isValid(rssi), pathLossExponent > 0 else { return nil }
        return pow(10.0, Double(txPowerAtOneMeter - rssi) / (10.0 * pathLossExponent))
    }

    public static func describe(rssi: Int) -> String {
        guard let meters = meters(rssi: rssi) else { return "—" }
        if meters < 1 { return "<1 m" }
        if meters > 20 { return ">20 m" }
        return String(format: "≈%.1f m", meters)
    }
}
