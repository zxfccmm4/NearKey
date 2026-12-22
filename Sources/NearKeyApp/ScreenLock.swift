import AppKit
import IOKit
import NearKeyCore

/// Reads the macOS lock-screen state without private APIs.
///
/// macOS 27 note: `CGSSessionScreenIsLocked` is not always present. We read
/// both it and the IORegistry root property `IOConsoleLocked`, and require
/// the session facts to prove we're looking at the current user's console.
enum ScreenLockProbe {
    struct Snapshot {
        /// Display-level verdict. May use the weaker "lock UI is frontmost" hint.
        let isLocked: Bool?
        /// Authoritative verdict from ScreenLockEvaluator only (nil = unknown).
        /// This is the one that may authorize keystroke delivery.
        let authoritativeIsLocked: Bool?
        let consoleLocked: Bool?
        let legacy: Bool?
        let frontmostBundleID: String?

        var text: String {
            let locked = isLocked.map(String.init) ?? "未知"
            let legacy = legacy.map(String.init) ?? "无"
            let console = consoleLocked.map(String.init) ?? "无"
            let authoritative = authoritativeIsLocked.map(String.init) ?? "未知"
            return "locked=\(locked) · authoritative=\(authoritative) · CGSSessionScreenIsLocked=\(legacy) · IOConsoleLocked=\(console) · 前台=\(frontmostBundleID ?? "?")"
        }
    }

    static func snapshot() -> Snapshot {
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        let consoleLocked = readIOConsoleLocked()
        let legacy = (session?["CGSSessionScreenIsLocked"] as? NSNumber)?.boolValue
        let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier

        let authoritative = ScreenLockEvaluator.evaluate(
            session: session,
            consoleLocked: consoleLocked,
            userID: getuid()
        )
        var evaluated = authoritative

        // Fallback when the session dictionary has no usable lock key: the
        // system lock UI being frontmost is a weaker, display-only observation.
        // `isLockedForSafety()` does NOT accept it (it uses authoritativeIsLocked).
        if evaluated == nil, let front,
           front == "com.apple.loginwindow" || front == "com.apple.PlatformSSO.PlatformSSOUIAgent" {
            evaluated = true
        }
        return Snapshot(isLocked: evaluated, authoritativeIsLocked: authoritative, consoleLocked: consoleLocked, legacy: legacy, frontmostBundleID: front)
    }

    static func isLockedForSafety() -> Bool {
        snapshot().authoritativeIsLocked == true
    }

    private static func readIOConsoleLocked() -> Bool? {
        let root = IORegistryGetRootEntry(kIOMainPortDefault)
        guard root != 0 else { return nil }
        defer { IOObjectRelease(root) }
        guard let raw = IORegistryEntryCreateCFProperty(
            root, "IOConsoleLocked" as CFString, kCFAllocatorDefault, 0
        )?.takeRetainedValue() else { return nil }
        guard CFGetTypeID(raw) == CFBooleanGetTypeID() else { return nil }
        return (raw as? NSNumber)?.boolValue
    }
}
