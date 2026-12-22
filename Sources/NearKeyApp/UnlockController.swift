import AppKit
import ApplicationServices
import CoreGraphics
import Foundation
import NearKeyCore

/// Delivers the stored login password to macOS's own lock-screen password box.
///
/// This is the security-critical part (BLEUnlock issue #182): never post to the
/// global event tap, never trust a single earlier "is locked" check, and abort
/// the moment the world stops looking exactly like the lock screen we verified.
final class UnlockController {
    enum Result: Equatable {
        case success
        case skipped(String)
        case failed(String)
    }

    private let keychain: KeychainStore
    private(set) var consecutiveFailures = 0
    private var attemptInFlight = false

    init(keychain: KeychainStore) {
        self.keychain = keychain
    }

    func resetFailureCount() {
        consecutiveFailures = 0
    }

    /// Gate checks happen synchronously on the main thread, then the actual
    /// key delivery happens on a background queue. `completion` is on main.
    func attemptUnlock(allowPlatformSSO: Bool, completion: @escaping (Result) -> Void) {
        guard !attemptInFlight else {
            completion(.skipped("已有解锁尝试进行中"))
            return
        }
        guard Permissions.accessibilityTrusted() else {
            completion(.skipped("缺少「辅助功能」权限"))
            return
        }
        guard Permissions.postEventAccess() else {
            completion(.skipped("缺少「Post Event Access」权限"))
            return
        }
        guard let password = keychain.readPassword(), !password.isEmpty else {
            completion(.skipped("尚未在钥匙串中保存登录密码"))
            return
        }
        guard ScreenLockProbe.isLockedForSafety() else {
            completion(.skipped("当前不在锁屏状态"))
            return
        }
        guard let target = UnlockTargetResolver.current(allowPlatformSSO: allowPlatformSSO) else {
            completion(.skipped("前台不是受信任的 loginwindow 锁屏界面"))
            return
        }
        guard let focus = UnlockTargetResolver.focusedSecureTextField(pid: target.pid) else {
            completion(.skipped("焦点不在原生密码框（AXSecureTextField）"))
            return
        }

        attemptInFlight = true
        DispatchQueue.global(qos: .userInteractive).async { [weak self] in
            let result = Self.deliver(password: password, target: target, initialFocus: focus, allowPlatformSSO: allowPlatformSSO)
            DispatchQueue.main.async {
                guard let self else { return }
                self.attemptInFlight = false
                switch result {
                case .success:
                    self.consecutiveFailures = 0
                case .failed:
                    self.consecutiveFailures += 1
                case .skipped:
                    break
                }
                completion(result)
            }
        }
    }

    private static func deliver(
        password: String,
        target: UnlockTarget,
        initialFocus: AXUIElement,
        allowPlatformSSO: Bool
    ) -> Result {
        let source = CGEventSource(stateID: .hidSystemState)
        let expectedFocus: AXUIElement = initialFocus

        for unit in Array(password.utf16) {
            if let failure = revalidationFailure(target: target, expectedFocus: expectedFocus, allowPlatformSSO: allowPlatformSSO) {
                return .failed(failure)
            }
            sendUnicode(unit, to: target.pid, source: source)
            usleep(12_000)
        }

        // Re-check once more immediately before Return: a lock-state, focus or
        // target change in the last instant must abort the submission too.
        if let failure = revalidationFailure(target: target, expectedFocus: expectedFocus, allowPlatformSSO: allowPlatformSSO) {
            return .failed(failure)
        }

        // Return key: virtual key code 0x24 (not 0x4C / keypad enter).
        if let down = CGEvent(keyboardEventSource: source, virtualKey: 0x24, keyDown: true),
           let up = CGEvent(keyboardEventSource: source, virtualKey: 0x24, keyDown: false) {
            down.postToPid(target.pid)
            up.postToPid(target.pid)
        }

        // Success is only claimed when the screen actually became unlocked.
        let deadline = Date().addingTimeInterval(3.0)
        while Date() < deadline {
            if ScreenLockProbe.snapshot().authoritativeIsLocked == false { return .success }
            usleep(150_000)
        }
        return .failed("已投递密码但 3 秒内未观察到解锁")
    }

    /// Returns a failure description when the world no longer looks like the
    /// verified lock screen; nil when it is still safe to deliver one key.
    private static func revalidationFailure(
        target: UnlockTarget,
        expectedFocus: AXUIElement,
        allowPlatformSSO: Bool
    ) -> String? {
        guard ScreenLockProbe.isLockedForSafety() else {
            return "投递途中锁屏状态变化，已中止"
        }
        guard let current = UnlockTargetResolver.current(allowPlatformSSO: allowPlatformSSO),
              current.pid == target.pid else {
            return "受信任的锁屏界面不再在前台，已中止"
        }
        guard let focus = UnlockTargetResolver.focusedSecureTextField(pid: target.pid) else {
            return "焦点不再是原生密码框，已中止"
        }
        guard CFEqual(expectedFocus, focus) else {
            return "焦点元素已改变，已中止"
        }
        return nil
    }

    private static func sendUnicode(_ unit: UInt16, to pid: pid_t, source: CGEventSource?) {
        var character = unit
        guard let down = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: true),
              let up = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: false)
        else { return }
        down.keyboardSetUnicodeString(stringLength: 1, unicodeString: &character)
        up.keyboardSetUnicodeString(stringLength: 1, unicodeString: &character)
        down.postToPid(pid)
        up.postToPid(pid)
    }
}
