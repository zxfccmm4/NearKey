import AppKit
import ApplicationServices
import CoreBluetooth
import CoreGraphics

/// Thin wrappers around macOS's three separate permissions relevant to NearKey.
enum Permissions {
    enum BluetoothStatus: String {
        case allowed, denied, notDetermined, restricted, unknown
    }

    static func bluetoothStatus() -> BluetoothStatus {
        switch CBCentralManager.authorization {
        case .allowedAlways: return .allowed
        case .denied: return .denied
        case .notDetermined: return .notDetermined
        case .restricted: return .restricted
        @unknown default: return .unknown
        }
    }

    static func accessibilityTrusted() -> Bool {
        AXIsProcessTrusted()
    }

    /// macOS 10.15+ has a separate "Post Event Access" permission used by CGEvent.postToPid.
    static func postEventAccess() -> Bool {
        CGPreflightPostEventAccess()
    }

    /// Ask macOS to show its Accessibility prompt (may be a no-op on newer macOS).
    static func promptAccessibility() {
        let key = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
        _ = AXIsProcessTrustedWithOptions([key: true] as CFDictionary)
    }

    /// Ask macOS to show its Post Event prompt.
    static func promptPostEvent() {
        _ = CGRequestPostEventAccess()
    }

    static func openAccessibilitySettings() {
        openPrivacyPane(anchor: "Privacy_Accessibility")
    }

    static func openPostEventSettings() {
        openPrivacyPane(anchor: "Privacy_ListenEvent")
    }

    private static func openPrivacyPane(anchor: String) {
        let modern = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?\(anchor)"
        if let url = URL(string: modern), NSWorkspace.shared.open(url) { return }
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?\(anchor)") {
            NSWorkspace.shared.open(url)
        }
    }
}
