import Foundation
import IOKit.pwr_mgt

/// Private-API wrappers used by every BLE proximity unlocker on macOS:
/// there is no public "lock screen" / "wake display" API.
enum SystemActions {
    typealias LockScreenFunction = @convention(c) () -> Int32

    private static let loginFramework = dlopen(
        "/System/Library/PrivateFrameworks/login.framework/Versions/A/login",
        RTLD_NOW
    )

    /// Calls the private `SACLockScreenImmediate` (same symbol BLEUnlock uses).
    @discardableResult
    static func lockScreen() -> Bool {
        guard let handle = loginFramework,
              let symbol = dlsym(handle, "SACLockScreenImmediate") else { return false }
        let function = unsafeBitCast(symbol, to: LockScreenFunction.self)
        return function() == 0
    }

    /// Declare user activity so a locked/display-sleeping Mac wakes its display.
    static func wakeDisplay() {
        var assertionID: IOPMAssertionID = 0
        _ = IOPMAssertionDeclareUserActivity("NearKey proximity wake" as CFString, kIOPMUserActiveLocal, &assertionID)
    }
}
