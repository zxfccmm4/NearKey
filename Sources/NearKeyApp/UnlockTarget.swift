import AppKit
import ApplicationServices
import Foundation

struct UnlockTarget {
    let pid: pid_t
    let bundleID: String
    let executablePath: String
}

/// Resolves the one system process that is allowed to receive the stored login
/// password. Exact bundle id + executable path only: never "whatever is frontmost".
enum UnlockTargetResolver {
    static let classicBundleID = "com.apple.loginwindow"
    static let classicPath = "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow"
    static let platformSSOBundleID = "com.apple.PlatformSSO.PlatformSSOUIAgent"
    static let platformSSOPath = "/System/Library/PrivateFrameworks/PlatformSSO.framework/Support/PlatformSSOUIAgent.app/Contents/MacOS/PlatformSSOUIAgent"

    static func target(for app: NSRunningApplication, allowPlatformSSO: Bool) -> UnlockTarget? {
        guard let bundleID = app.bundleIdentifier,
              let path = app.executableURL?.resolvingSymlinksInPath().path else { return nil }
        if bundleID == classicBundleID, path == classicPath {
            return UnlockTarget(pid: app.processIdentifier, bundleID: bundleID, executablePath: path)
        }
        if allowPlatformSSO, bundleID == platformSSOBundleID, path == platformSSOPath {
            return UnlockTarget(pid: app.processIdentifier, bundleID: bundleID, executablePath: path)
        }
        return nil
    }

    static func current(allowPlatformSSO: Bool) -> UnlockTarget? {
        guard let app = NSWorkspace.shared.frontmostApplication, app.isActive else { return nil }
        return target(for: app, allowPlatformSSO: allowPlatformSSO)
    }

    /// The focused element of the target process only if it is a native secure
    /// text field (AXTextField / AXSecureTextField). Never a web field.
    static func focusedSecureTextField(pid: pid_t) -> AXUIElement? {
        let appElement = AXUIElementCreateApplication(pid)
        guard let focused = copyAttribute(appElement, kAXFocusedUIElementAttribute) else { return nil }
        guard CFGetTypeID(focused) == AXUIElementGetTypeID() else { return nil }
        let element = focused as! AXUIElement
        guard let role = copyAttribute(element, kAXRoleAttribute) as? String,
              let subrole = copyAttribute(element, kAXSubroleAttribute) as? String,
              role == "AXTextField", subrole == "AXSecureTextField"
        else { return nil }
        return element
    }

    private static func copyAttribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var value: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(element, name as CFString, &value)
        return error == .success ? value : nil
    }
}
