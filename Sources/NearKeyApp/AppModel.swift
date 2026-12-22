import AppKit
import Combine
import CoreBluetooth
import NearKeyCore

/// One BLE peripheral row shown in the device picker.
struct DiscoveredDevice: Identifiable, Equatable {
    let id: UUID
    var name: String
    var rssi: Int
    var lastSeen: Date
    var isNamed: Bool
}

/// Persisted user settings (UserDefaults JSON).
struct StoredSettings: Codable, Equatable {
    var selectedDeviceID: String?
    var selectedDeviceName: String?
    var proximity: ProximityConfig = .default
    /// Off by default: auto-unlock is the security-sensitive half.
    var autoUnlockEnabled: Bool = false
    var wakeOnProximity: Bool = true
    var onboardingCompleted: Bool = false
    /// Opt-in for macOS 27's Platform SSO lock screen (off by default).
    var allowPlatformSSO: Bool = false
}

final class SettingsStore {
    private let defaults: UserDefaults
    private let key = "nearkey.settings.v1"

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    func load() -> StoredSettings {
        guard let data = defaults.data(forKey: key),
              let settings = try? JSONDecoder().decode(StoredSettings.self, from: data)
        else { return StoredSettings() }
        return settings
    }

    func save(_ settings: StoredSettings) {
        guard let data = try? JSONEncoder().encode(settings) else { return }
        defaults.set(data, forKey: key)
    }
}

/// Observable view state shared by the menu bar, Settings and Onboarding.
final class AppModel: ObservableObject {
    @Published var settings: StoredSettings = StoredSettings()

    // Live telemetry
    @Published var presence: Presence = .unknown
    @Published var smoothedRSSI: Int?
    @Published var rawRSSI: Int?
    @Published var lastEvent: String = "—"
    @Published var lastUnlockResult: String = "—"
    @Published var monitorStateText: String = "蓝牙状态未知"
    @Published var isMonitoring: Bool = false
    @Published var isPaused: Bool = false
    @Published var discovered: [DiscoveredDevice] = []

    // Permission snapshot (refreshed by Coordinator)
    @Published var bluetoothAuthorization: CBManagerAuthorization = CBCentralManager.authorization
    @Published var accessibilityTrusted: Bool = false
    @Published var postEventAccess: Bool = false
    @Published var hasPassword: Bool = false
    @Published var screenLockSnapshotText: String = "—"
    @Published var showOnboarding: Bool = false
    @Published var showSettings: Bool = false

    var selectedDeviceName: String {
        settings.selectedDeviceName ?? "未选择设备"
    }

    var presenceText: String {
        switch presence {
        case .unknown: return "未知"
        case .near: return "在场"
        case .away: return "已离开"
        }
    }

    var rssiText: String {
        guard let smoothed = smoothedRSSI else { return "—" }
        if let raw = rawRSSI { return "平滑 \(smoothed) dBm（原始 \(raw)）" }
        return "平滑 \(smoothed) dBm"
    }
}
