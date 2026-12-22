import Foundation

/// Pure evaluation of the (macOS 27-safe) lock-screen observations.
///
/// Inputs come from `CGSessionCopyCurrentDictionary()` and the IORegistry root
/// property `IOConsoleLocked`. `nil` means "unknown / contradictory" and must
/// never authorize keystroke delivery.
public enum ScreenLockEvaluator {
    public static func evaluate(
        session: [String: Any]?,
        consoleLocked: Bool?,
        userID: UInt32
    ) -> Bool? {
        guard let session,
              let sessionUser = (session["kCGSSessionUserIDKey"] as? NSNumber)?.uint32Value,
              sessionUser == userID,
              (session["kCGSSessionOnConsoleKey"] as? NSNumber)?.boolValue == true,
              (session["kCGSessionLoginDoneKey"] as? NSNumber)?.boolValue == true
        else { return nil }

        let legacy = (session["CGSSessionScreenIsLocked"] as? NSNumber)?.boolValue
        if let legacy, let consoleLocked, legacy != consoleLocked {
            return nil // a transition or conflicting observations must not authorize input
        }
        return consoleLocked ?? legacy
    }
}
